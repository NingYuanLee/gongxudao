//! MCP 标准输入输出服务。每行一个 JSON-RPC 消息，输出流只写协议内容。
use super::*;
use std::io::{self, BufRead, Write};
fn failure(id: &Value, code: i32, message: &str) -> Value {
    json!({"jsonrpc":"2.0","id":id,"error":{"code":code,"message":message}})
}
fn handle(q: Value) -> Option<Value> {
    let id = &q["id"];
    let fail = |code, s: &str| Some(failure(id, code, s));
    if q["jsonrpc"] != "2.0" || !q["method"].is_string() {
        return fail(-32600, "Invalid Request");
    }
    q.get("id")?;
    if !id.is_string() && !id.is_number() {
        return fail(-32600, "Invalid id");
    }
    let p = &q["params"];
    let result = match q["method"].as_str()? {
        "initialize" => {
            let supported = ["2025-11-25", "2025-06-18", "2025-03-26", "2024-11-05"];
            let version = p["protocolVersion"]
                .as_str()
                .filter(|v| supported.contains(v))
                .unwrap_or(supported[0]);
            json!({"protocolVersion":version,"capabilities":{"tools":{"listChanged":false}},"serverInfo":{"name":"gongxudao","version":env!("CARGO_PKG_VERSION")},"instructions":"共序岛工具直接执行，不另行弹窗。只按用户明确要求操作，不要自行读取私人内容或执行删除。"})
        }
        "ping" => json!({}),
        "tools/list" => json!({"tools":catalog()}),
        "tools/call" => {
            let Some(name) = p["name"].as_str() else {
                return fail(-32602, "Missing tool name");
            };
            let args = p.get("arguments").cloned().unwrap_or_else(|| json!({}));
            if !args.is_object() || !exposed().any(|t| t.name == name) {
                return fail(-32602, "Invalid arguments or unknown tool");
            }
            match invoke(name, args) {
                Ok(v) if name == "screen_capture" => {
                    json!({"content":[{"type":"image","mimeType":"image/png","data":v["base64"]}]})
                }
                Ok(v) => json!({"content":[{"type":"text","text":v.to_string()}],"isError":false}),
                Err(e) => json!({"content":[{"type":"text","text":e}],"isError":true}),
            }
        }
        _ => return fail(-32601, "Method not found"),
    };
    Some(json!({"jsonrpc":"2.0","id":id,"result":result}))
}
pub fn run() {
    let mut input = io::stdin().lock();
    let mut output = io::stdout().lock();
    let mut line = Vec::new();
    loop {
        line.clear();
        match input
            .by_ref()
            .take(channel::REQUEST as u64 + 2)
            .read_until(b'\n', &mut line)
        {
            Ok(0) | Err(_) => return,
            Ok(_) => {}
        }
        let reply = if line.len() > channel::REQUEST {
            if !line.ends_with(b"\n") {
                let _ = input.skip_until(b'\n');
            }
            Some(failure(&Value::Null, -32600, "Request too large"))
        } else {
            match serde_json::from_slice(&line) {
                Ok(v) => handle(v),
                Err(_) => Some(failure(&Value::Null, -32700, "Parse error")),
            }
        };
        if let Some(r) = reply {
            if writeln!(output, "{r}")
                .and_then(|_| output.flush())
                .is_err()
            {
                break;
            }
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn handshake_tools_and_no_execution_on_notifications() {
        let q = |id: i32, name: &str| handle(json!({"jsonrpc":"2.0","id":id,"method":name}));
        assert_eq!(
            q(1, "initialize").unwrap()["result"]["serverInfo"]["name"],
            "gongxudao"
        );
        assert_eq!(q(2, "tools/list").unwrap()["result"]["tools"], catalog());
        assert!(handle(
            json!({"jsonrpc":"2.0","method":"tools/call","params":{"name":"pet_play"}})
        )
        .is_none());
        assert_eq!(q(3, "tools/call").unwrap()["error"]["code"], -32602);
    }
}
