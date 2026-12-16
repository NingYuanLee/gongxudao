//! 地名：把两位小数的经纬度反向地理编码为城市名。
//!
//! 只在天气刷新成功拿到坐标后调用；取不到地名时返回 `None`，由界面退回只显示
//! 经纬度，不按坐标猜测城市。
use std::sync::atomic::AtomicBool;

/// 反向地理编码的请求路径。坐标与发给天气服务的精度一致（两位小数）。
fn request_path(latitude: f64, longitude: f64) -> String {
    format!(
        "/data/reverse-geocode-client?latitude={latitude:.2}&longitude={longitude:.2}&localityLanguage=zh"
    )
}

/// 取城市名；城市缺失时退回省级行政区，再缺失退回国家名，都没有则返回 `None`。
pub(crate) fn place(latitude: f64, longitude: f64, cancel: &AtomicBool) -> Option<String> {
    let bytes = super::http::get(
        "api.bigdatacloud.net",
        &request_path(latitude, longitude),
        "Gongxudao/0.2 Geocode",
        cancel,
        64 * 1024,
    )
    .ok()?;
    parse(&bytes)
}

fn parse(bytes: &[u8]) -> Option<String> {
    let data: serde_json::Value = serde_json::from_slice(bytes).ok()?;
    ["city", "principalSubdivision", "countryName"]
        .into_iter()
        .filter_map(|key| data[key].as_str())
        .map(str::trim)
        .find(|value| !value.is_empty())
        .map(str::to_string)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_coarse_coordinates_are_sent() {
        let path = request_path(39.904234, 116.407396);
        assert!(path.contains("latitude=39.90&longitude=116.41"));
        assert!(!path.contains("904234"));
    }

    #[test]
    fn falls_back_from_city_to_subdivision_and_country() {
        let json = |value: &str| parse(value.as_bytes());
        assert_eq!(
            json(r#"{"city":"北京市","principalSubdivision":"北京市"}"#).as_deref(),
            Some("北京市")
        );
        assert_eq!(
            json(r#"{"city":"  ","principalSubdivision":"浙江省"}"#).as_deref(),
            Some("浙江省")
        );
        assert_eq!(
            json(r#"{"countryName":"中华人民共和国"}"#).as_deref(),
            Some("中华人民共和国")
        );
        assert_eq!(json(r#"{"city":null}"#), None);
        assert_eq!(json("not-json"), None);
        assert_eq!(json("{}"), None);
    }
}
