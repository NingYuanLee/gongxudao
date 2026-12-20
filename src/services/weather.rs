//! 天气：后台线程按间隔拉取当前天气，失败时保留上一次数据并标记为过期。
use std::{
    sync::{
        atomic::{AtomicBool, Ordering},
        mpsc::{self, Receiver},
        Arc, Mutex, OnceLock,
    },
    thread::JoinHandle,
    time::{Duration, Instant},
};
use windows::{
    Devices::Geolocation::{GeolocationAccessStatus, Geolocator, PositionAccuracy},
    Foundation::{AsyncStatus, IAsyncOperation, TimeSpan},
    Win32::System::WinRT::{
        RoInitialize, RoUninitialize, RO_INIT_MULTITHREADED, RO_INIT_SINGLETHREADED,
    },
};

/// 未来某一天的预报，星期已按定位地点的日期换算。
#[derive(Clone)]
pub struct Day {
    pub weekday: String,
    pub icon: Option<crate::icons::weather_icon::Icon>,
    pub description: String,
    pub high: f64,
    pub low: f64,
    pub precipitation: u32,
    pub wind: f64,
}

/// 卡片根据数值独立排版各项指标，不从主岛或设置的摘要反解温度和风速。
#[derive(Clone, Copy)]
pub struct Current {
    pub description: &'static str,
    pub temperature: f64,
    pub feels: f64,
    pub humidity: f64,
    pub wind: f64,
}

#[derive(Clone)]
pub struct View {
    pub heading: String,
    pub current: Option<Current>,
    /// 主岛状态板显示的天气文字与温度，不含城市名。
    pub compact: String,
    pub summary: String,
    pub details: String,
    pub icon: Option<crate::icons::weather_icon::Icon>,
    pub stale: bool,
    /// 反向地理编码得到的地名；取不到时为空，界面退回只显示经纬度。
    pub place: Option<String>,
    /// 两位小数的经纬度，与发给天气服务的精度一致。
    pub coordinates: Option<(f64, f64)>,
    /// 未来 7 天预报，首项是定位地点的今天。
    pub daily: Vec<Day>,
}
impl Default for View {
    fn default() -> Self {
        Self {
            heading: "当地天气".into(),
            current: None,
            compact: String::new(),
            summary: "点击「定位天气」，获取设备所在地天气".into(),
            details: "需 Windows 定位授权 · 数据来源 Open-Meteo".into(),
            icon: None,
            stale: false,
            place: None,
            coordinates: None,
            daily: Vec::new(),
        }
    }
}
fn view_store() -> &'static Mutex<Arc<View>> {
    static VIEW: OnceLock<Mutex<Arc<View>>> = OnceLock::new();
    VIEW.get_or_init(|| Mutex::new(Arc::default()))
}
pub fn view() -> Arc<View> {
    view_store().lock().unwrap().clone()
}
fn show(view: View) {
    *view_store().lock().unwrap() = Arc::new(view);
}

/// 测试用：把合成视图放进全局天气状态，供界面预览使用。
#[cfg(test)]
pub(crate) fn show_for_test(view: View) {
    show(view);
}

pub struct Apartment;
impl Apartment {
    pub fn ui() -> Result<Self, String> {
        unsafe { RoInitialize(RO_INIT_SINGLETHREADED) }
            .map_err(|e| format!("初始化系统定位失败：{e}"))?;
        Ok(Self)
    }
    pub(crate) fn worker() -> Result<Self, String> {
        unsafe { RoInitialize(RO_INIT_MULTITHREADED) }.map_err(|e| e.to_string())?;
        Ok(Self)
    }
}
impl Drop for Apartment {
    fn drop(&mut self) {
        unsafe {
            RoUninitialize();
        }
    }
}

#[derive(Clone, Copy)]
struct Coordinates {
    latitude: f64,
    longitude: f64,
}
impl Coordinates {
    fn new(latitude: f64, longitude: f64) -> Result<Self, String> {
        if !latitude.is_finite()
            || !longitude.is_finite()
            || !(-90.0..=90.0).contains(&latitude)
            || !(-180.0..=180.0).contains(&longitude)
        {
            return Err("设备返回的位置坐标无效".into());
        }
        Ok(Self {
            latitude: (latitude * 100.).round() / 100.,
            longitude: (longitude * 100.).round() / 100.,
        })
    }
    fn request_path(self) -> String {
        format!("/v1/forecast?latitude={:.2}&longitude={:.2}&current=temperature_2m,apparent_temperature,relative_humidity_2m,weather_code,is_day,wind_speed_10m&daily=weather_code,temperature_2m_max,temperature_2m_min,precipitation_probability_max,wind_speed_10m_max&wind_speed_unit=ms&forecast_days=7&timezone=auto&timeformat=unixtime",self.latitude,self.longitude)
    }
}

fn location_error(error: windows::core::Error) -> String {
    if error.code().0 as u32 == 0x80070005 {
        "Windows 未允许定位，请点击「定位设置」开启定位服务和桌面应用访问".into()
    } else {
        format!(
            "设备定位不可用，请检查定位服务或稍后重试（0x{:08X}）",
            error.code().0 as u32
        )
    }
}

fn locate(cancel: &AtomicBool) -> Result<Coordinates, String> {
    let _apartment = Apartment::worker()?;
    let locator = Geolocator::new().map_err(location_error)?;
    locator
        .SetDesiredAccuracy(PositionAccuracy::Default)
        .map_err(location_error)?;
    let operation = locator
        .GetGeopositionAsyncWithAgeAndTimeout(
            TimeSpan {
                Duration: 300 * 10_000_000,
            },
            TimeSpan {
                Duration: 15 * 10_000_000,
            },
        )
        .map_err(location_error)?;
    let deadline = Instant::now() + Duration::from_secs(20);
    loop {
        if cancel.load(Ordering::Relaxed) || Instant::now() >= deadline {
            let _ = operation.Cancel();
            return Err("设备定位超时，请稍后重试".into());
        }
        if operation.Status().map_err(location_error)? != AsyncStatus::Started {
            break;
        }
        std::thread::sleep(Duration::from_millis(100));
    }
    let point = operation
        .GetResults()
        .map_err(location_error)?
        .Coordinate()
        .map_err(location_error)?
        .Point()
        .map_err(location_error)?
        .Position()
        .map_err(location_error)?;
    Coordinates::new(point.Latitude, point.Longitude)
}

fn download(position: Coordinates, cancel: &AtomicBool) -> Result<Vec<u8>, String> {
    super::http::get(
        "api.open-meteo.com",
        &position.request_path(),
        "Gongxudao/0.2 Weather",
        cancel,
        128 * 1024,
    )
}

fn condition(code: i64) -> &'static str {
    match code {
        0 => "晴",
        1 => "少云",
        2 => "多云",
        3 => "阴",
        45 | 48 => "雾",
        51 | 53 | 55 => "毛毛雨",
        56 | 57 => "冻毛毛雨",
        61 => "小雨",
        63 => "中雨",
        65 => "大雨",
        66 | 67 => "冻雨",
        71 => "小雪",
        73 => "中雪",
        75 => "大雪",
        77 => "米雪",
        80..=82 => "阵雨",
        85 | 86 => "阵雪",
        95 | 96 | 97 | 99 => "雷雨",
        _ => "天气未知",
    }
}

const WEEKDAYS: [&str; 7] = ["周日", "周一", "周二", "周三", "周四", "周五", "周六"];

/// 1970-01-01 是周四；按定位地点的 UTC 偏移换算星期。
fn weekday(unix: i64, offset: i64) -> String {
    let days = (unix + offset).div_euclid(86_400);
    WEEKDAYS[(days + 4).rem_euclid(7) as usize].into()
}

fn parse(
    bytes: &[u8],
    place: Option<String>,
    coordinates: Option<(f64, f64)>,
) -> Result<View, String> {
    let data: serde_json::Value =
        serde_json::from_slice(bytes).map_err(|_| "天气服务返回的内容无法解析".to_string())?;
    let invalid = || "天气数据缺失或格式不正确，请稍后重试".to_string();
    if data["error"].as_bool() == Some(true) {
        return Err("天气服务返回错误，请稍后重试".into());
    }
    if data["current_units"]["temperature_2m"].as_str() != Some("°C")
        || data["current_units"]["wind_speed_10m"].as_str() != Some("m/s")
        || data["daily_units"]["temperature_2m_max"].as_str() != Some("°C")
        || data["daily_units"]["wind_speed_10m_max"].as_str() != Some("m/s")
        || data["daily_units"]["precipitation_probability_max"].as_str() != Some("%")
    {
        return Err(invalid());
    }
    let number =
        |value: &serde_json::Value| value.as_f64().filter(|v| v.is_finite()).ok_or_else(invalid);
    let current = &data["current"];
    let temperature = number(&current["temperature_2m"])?;
    let feels = number(&current["apparent_temperature"])?;
    let humidity = number(&current["relative_humidity_2m"])?;
    let wind = number(&current["wind_speed_10m"])?;
    let observed = current["time"].as_u64().ok_or_else(invalid)?;
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_err(|_| invalid())?
        .as_secs();
    if observed.abs_diff(now) > 6 * 3600 {
        return Err("天气服务返回的数据已过期，请稍后重试".into());
    }
    if !(-100.0..=70.0).contains(&temperature) || !(0.0..=100.0).contains(&humidity) || wind < 0. {
        return Err(invalid());
    }
    let code = current["weather_code"].as_i64().ok_or_else(invalid)?;
    let description = condition(code);
    let offset = data["utc_offset_seconds"].as_i64().unwrap_or(0);
    let daily = &data["daily"];
    let series = |key: &str| daily[key].as_array().ok_or_else(invalid);
    let times = series("time")?;
    if times.len() != 7 {
        return Err(invalid());
    }
    let codes = series("weather_code")?;
    let highs = series("temperature_2m_max")?;
    let lows = series("temperature_2m_min")?;
    let rain = series("precipitation_probability_max")?;
    let gusts = series("wind_speed_10m_max")?;
    let mut days = Vec::with_capacity(7);
    for index in 0..7 {
        let time = times[index].as_i64().ok_or_else(invalid)?;
        let high = number(&highs[index])?;
        let low = number(&lows[index])?;
        let precipitation = number(&rain[index])?;
        let gust = number(&gusts[index])?;
        if low > high || !(0.0..=100.0).contains(&precipitation) || gust < 0. {
            return Err(invalid());
        }
        let day_code = codes[index].as_i64().ok_or_else(invalid)?;
        days.push(Day {
            weekday: if index == 0 {
                "今天".into()
            } else {
                weekday(time, offset)
            },
            icon: crate::icons::weather_icon::from_code(day_code, false),
            description: condition(day_code).into(),
            high,
            low,
            precipitation: precipitation.round() as u32,
            wind: gust,
        });
    }
    let t = crate::config::settings::clock();
    let label = place.clone().unwrap_or_else(|| "设备所在地".into());
    Ok(View {
        heading: format!("当地天气 · {:02}:{:02}更新", t.wHour, t.wMinute),
        current: Some(Current {
            description,
            temperature,
            feels,
            humidity,
            wind,
        }),
        compact: format!("{description} {temperature:.0}℃"),
        summary: format!("{label} · {description} {temperature:.1}℃  体感{feels:.1}℃"),
        details: format!(
            "湿度{humidity:.0}%  风{wind:.1}m/s  当地今日{:.0}～{:.0}℃",
            days[0].low, days[0].high
        ),
        icon: crate::icons::weather_icon::from_code(code, current["is_day"].as_i64() == Some(0)),
        stale: false,
        place,
        coordinates,
        daily: days,
    })
}

pub struct Controller {
    permission: Option<IAsyncOperation<GeolocationAccessStatus>>,
    permission_started: Instant,
    receiver: Option<Receiver<Result<View, String>>>,
    worker: Option<JoinHandle<()>>,
    cancel: Arc<AtomicBool>,
    last_good: Option<View>,
    next: Instant,
}
impl Controller {
    pub fn new() -> Self {
        Self {
            permission: None,
            permission_started: Instant::now(),
            receiver: None,
            worker: None,
            cancel: Arc::new(AtomicBool::new(false)),
            last_good: None,
            next: Instant::now(),
        }
    }
    fn fail(&mut self, error: String) {
        let mut state = self.last_good.clone().unwrap_or_else(|| View {
            summary: error.clone(),
            ..View::default()
        });
        state.heading = "天气 · 更新失败".into();
        state.stale = true;
        state.compact = if self.last_good.is_some() {
            "天气待更新".into()
        } else {
            "天气不可用".into()
        };
        state.details = error;
        show(state);
        self.next = Instant::now() + Duration::from_secs(300);
    }
    /// Call only from the foreground UI thread in response to the weather button.
    pub fn request(&mut self) {
        if self.permission.is_some() || self.receiver.is_some() {
            return;
        }
        match Geolocator::RequestAccessAsync() {
            Ok(operation) => {
                self.permission = Some(operation);
                self.permission_started = Instant::now();
                show(View {
                    heading: "天气 · 等待定位授权".into(),
                    compact: "等待定位".into(),
                    summary: "请允许 Windows 定位以提供当地天气".into(),
                    details: "如果未弹出提示，可查看系统定位设置".into(),
                    ..View::default()
                });
            }
            Err(e) => self.fail(location_error(e)),
        }
    }
    fn start(&mut self) {
        self.cancel = Arc::new(AtomicBool::new(false));
        let cancel = Arc::clone(&self.cancel);
        let (tx, rx) = mpsc::channel();
        self.receiver = Some(rx);
        let mut state = self.last_good.clone().unwrap_or_default();
        state.heading = "天气 · 正在定位与更新".into();
        if self.last_good.is_none() {
            state.summary = "正在获取设备位置与天气…".into();
            state.compact = "获取天气…".into();
        }
        show(state);
        self.worker = Some(std::thread::spawn(move || {
            let result = locate(&cancel).and_then(|location| {
                let data = download(location, &cancel)?;
                let place = super::geocode::place(location.latitude, location.longitude, &cancel);
                parse(&data, place, Some((location.latitude, location.longitude)))
            });
            if !cancel.load(Ordering::Relaxed) {
                let _ = tx.send(result);
            }
        }));
    }
    pub fn disable(&mut self) -> Result<(), String> {
        let mut settings = crate::config::settings::snapshot();
        settings.weather_enabled = false;
        crate::config::settings::save(settings).map_err(|e| e.to_string())?;
        if let Some(operation) = self.permission.take() {
            let _ = operation.Cancel();
        }
        self.cancel.store(true, Ordering::Relaxed);
        self.receiver = None;
        // A cancelled request owns no window and cannot update the UI.
        self.worker.take();
        self.last_good = None;
        show(View::default());
        Ok(())
    }
    pub fn tick(&mut self) {
        if let Some(operation) = &self.permission {
            match operation.Status() {
                Ok(AsyncStatus::Started)
                    if self.permission_started.elapsed() < Duration::from_secs(120) =>
                {
                    return
                }
                Ok(AsyncStatus::Started) => {
                    let operation = self.permission.take().unwrap();
                    let _ = operation.Cancel();
                    self.fail("定位授权尚未完成，请再次点击定位天气".into());
                    return;
                }
                _ => {}
            }
            let result = self.permission.take().unwrap().GetResults();
            match result {
                Ok(GeolocationAccessStatus::Allowed) => {
                    let mut settings = crate::config::settings::snapshot();
                    settings.weather_enabled = true;
                    if let Err(error) = crate::config::settings::save(settings) {
                        self.fail(format!("无法保存天气设置：{error}"));
                        return;
                    }
                    self.start();
                }
                Ok(_) => self.fail("Windows 未允许定位，请点击「定位设置」检查权限后重试".into()),
                Err(error) => self.fail(location_error(error)),
            }
            return;
        }
        if let Some(receiver) = &self.receiver {
            let result = match receiver.try_recv() {
                Ok(result) => result,
                Err(mpsc::TryRecvError::Empty) => return,
                Err(_) => Err("天气更新中断，请重新刷新".into()),
            };
            self.receiver = None;
            if let Some(worker) = self.worker.take() {
                let _ = worker.join();
            }
            match result {
                Ok(state) => {
                    show(state.clone());
                    self.last_good = Some(state);
                    self.next = Instant::now() + Duration::from_secs(900);
                }
                Err(error) => self.fail(error),
            }
        } else if crate::config::settings::snapshot().weather_enabled && Instant::now() >= self.next
        {
            self.start();
        }
    }
}
impl Drop for Controller {
    fn drop(&mut self) {
        if let Some(operation) = self.permission.take() {
            let _ = operation.Cancel();
        }
        self.cancel.store(true, Ordering::Relaxed);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn response() -> serde_json::Value {
        let now = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_secs();
        serde_json::json!({
            "utc_offset_seconds": 28800,
            "current_units": {"temperature_2m": "°C", "wind_speed_10m": "m/s"},
            "daily_units": {
                "temperature_2m_max": "°C",
                "wind_speed_10m_max": "m/s",
                "precipitation_probability_max": "%"
            },
            "current": {
                "time": now,
                "temperature_2m": -2.5,
                "apparent_temperature": -5.0,
                "relative_humidity_2m": 80,
                "weather_code": 71,
                "wind_speed_10m": 3.2
            },
            "daily": {
                "time": [0, 86400, 172800, 259200, 345600, 432000, 518400],
                "weather_code": [71, 3, 2, 0, 61, 95, 45],
                "temperature_2m_max": [1.2, 0.5, -2.5, -2.7, -0.4, 3.1, -1.5],
                "temperature_2m_min": [-8.4, -7.1, -10.4, -12.5, -8.0, -8.1, -7.9],
                "precipitation_probability_max": [30, 0, 0, 0, 60, 80, 5],
                "wind_speed_10m_max": [4.1, 2.4, 2.2, 1.6, 2.0, 5.2, 3.4]
            }
        })
    }
    fn parse_value(value: &serde_json::Value) -> Result<View, String> {
        parse(&serde_json::to_vec(value).unwrap(), None, None)
    }
    #[test]
    fn real_units_and_negative_temperatures_are_displayed() {
        let state = parse_value(&response()).unwrap();
        assert!(state.summary.contains("小雪 -2.5℃"));
        assert!(state.details.contains("风3.2m/s"));
        assert!(state.details.contains("当地今日-8～1℃"));
        assert_eq!(state.icon, crate::icons::weather_icon::from_code(71, false));
        assert!(!state.stale);
        assert_eq!(state.daily.len(), 7);
        assert_eq!(state.daily[0].weekday, "今天");
        assert_eq!(state.daily[0].description, "小雪");
        assert_eq!(state.daily[4].precipitation, 60);
        assert_eq!(state.daily[5].wind, 5.2);
        assert!(state.place.is_none());
        assert!(state.coordinates.is_none());
    }
    #[test]
    fn place_and_coordinates_stay_on_the_card_but_not_the_island_text() {
        let state = parse(
            &serde_json::to_vec(&response()).unwrap(),
            Some("北京市".into()),
            Some((39.90, 116.41)),
        )
        .unwrap();
        let bare = parse_value(&response()).unwrap();
        assert_eq!(state.compact, bare.compact);
        assert!(state.compact.starts_with("小雪 "));
        assert!(!state.compact.contains("北京市"));
        assert!(state.summary.starts_with("北京市 ·"));
        assert_eq!(state.place.as_deref(), Some("北京市"));
        assert_eq!(state.coordinates, Some((39.90, 116.41)));
    }
    #[test]
    fn weekdays_follow_the_location_offset() {
        // 1970-01-01 是周四。
        assert_eq!(weekday(0, 0), "周四");
        assert_eq!(weekday(86_400, 0), "周五");
        assert_eq!(weekday(0, 28_800), "周四");
        // 偏移把时间推过午夜时换日。
        assert_eq!(weekday(86_399, 28_800), "周五");
    }
    #[test]
    fn refuses_missing_stale_or_incorrectly_scaled_data() {
        assert!(parse(b"{}", None, None).is_err());
        assert!(parse(b"not-json", None, None).is_err());
        let mut value = response();
        value["current"]["time"] = 0.into();
        assert!(parse_value(&value).is_err());
        let mut value = response();
        value["current_units"]["wind_speed_10m"] = "km/h".into();
        assert!(parse_value(&value).is_err());
        let mut value = response();
        value["daily_units"]["precipitation_probability_max"] = "mm".into();
        assert!(parse_value(&value).is_err());
        let mut value = response();
        value["current"]["temperature_2m"] = serde_json::Value::Null;
        assert!(parse_value(&value).is_err());
        let mut value = response();
        value["daily"]["temperature_2m_min"][0] = 9.0.into();
        assert!(parse_value(&value).is_err());
        let mut value = response();
        value["daily"]["time"] = serde_json::json!([0, 86400]);
        assert!(parse_value(&value).is_err());
    }
    #[test]
    fn weather_request_uses_only_coarse_valid_coordinates() {
        let path = Coordinates::new(39.904234, 116.407396)
            .unwrap()
            .request_path();
        assert!(path.contains("latitude=39.90&longitude=116.41"));
        assert!(!path.contains("904234"));
        assert!(Coordinates::new(f64::NAN, 0.).is_err());
        assert!(Coordinates::new(91., 0.).is_err());
        assert_eq!(condition(99), "雷雨");
        assert_eq!(condition(10000), "天气未知");
        assert!(path.contains("weather_code,is_day"));
        assert!(path.contains("forecast_days=7"));
        assert!(path.contains("precipitation_probability_max"));
        assert!(path.contains("wind_speed_10m_max"));
    }
    #[test]
    fn failed_refresh_keeps_last_data_and_marks_it_as_old() {
        let state = parse_value(&response()).unwrap();
        let mut controller = Controller::new();
        controller.last_good = Some(state.clone());
        controller.fail("网络不可用".into());
        let shown = view();
        assert_eq!(shown.summary, state.summary);
        assert_eq!(shown.heading, "天气 · 更新失败");
        assert_eq!(shown.details, "网络不可用");
        assert_eq!(shown.compact, "天气待更新");
        assert!(shown.stale);
        assert_eq!(shown.icon, state.icon);
        assert_eq!(shown.daily.len(), 7);
        assert!(
            location_error(windows::core::Error::from_hresult(windows::core::HRESULT(
                0x80070005u32 as i32
            )))
            .contains("定位设置")
        );
    }
    #[test]
    fn weather_symbols_use_reported_daylight_and_do_not_invent_unknown_conditions() {
        let mut data = response();
        data["current"]["weather_code"] = 0.into();
        data["current"]["is_day"] = 0.into();
        let state = parse_value(&data).unwrap();
        assert_eq!(state.icon, crate::icons::weather_icon::from_code(0, true));
        data["current"]["is_day"] = 1.into();
        assert_eq!(
            parse_value(&data).unwrap().icon,
            crate::icons::weather_icon::from_code(0, false)
        );
        data["current"]["weather_code"] = 10000.into();
        assert_eq!(parse_value(&data).unwrap().icon, None);
        data["current"]["weather_code"] = 97.into();
        let state = parse_value(&data).unwrap();
        assert!(state.compact.contains("雷雨"));
        assert_eq!(state.icon, crate::icons::weather_icon::from_code(97, false));
    }
    #[test]
    #[ignore = "uses the public weather endpoint with a fixed test city, no device location"]
    fn live_weather_endpoint() {
        let data = download(
            Coordinates::new(39.90, 116.41).unwrap(),
            &AtomicBool::new(false),
        )
        .unwrap();
        let state = parse(&data, None, Some((39.90, 116.41))).unwrap();
        println!("{}; {}", state.summary, state.details);
    }
}
