//! HTTP for the assistant: a blocking transport (ureq + rustls, native only) and a scripted
//! one for tests and the evaluation harness.

use serde_json::Value;

/// A request.
#[derive(Clone, Debug)]
pub struct HttpRequest {
    pub url: String,
    pub headers: Vec<(String, String)>,
    pub body: Value,
}

/// A response.
#[derive(Clone, Debug, Default)]
pub struct HttpResponse {
    pub status: u16,
    pub headers: Vec<(String, String)>,
    pub body: String,
}

impl HttpResponse {
    pub fn header(&self, name: &str) -> Option<&str> {
        self.headers.iter().find(|(k, _)| k.eq_ignore_ascii_case(name)).map(|(_, v)| v.as_str())
    }
}

/// Sends requests. `on_line` receives each line of a streamed body as it arrives.
pub trait Transport {
    fn post(&mut self, req: &HttpRequest, on_line: &mut dyn FnMut(&str)) -> Result<HttpResponse, String>;
    fn get(&mut self, url: &str, headers: &[(String, String)]) -> Result<HttpResponse, String>;
    fn sleep(&mut self, seconds: f64);
}

/// The network transport (native).
#[cfg(not(target_arch = "wasm32"))]
pub struct Ureq {
    agent: ureq::Agent,
}

#[cfg(not(target_arch = "wasm32"))]
impl Default for Ureq {
    fn default() -> Self {
        let cfg = ureq::Agent::config_builder().timeout_global(Some(std::time::Duration::from_secs(600))).http_status_as_error(false).build();
        Ureq { agent: ureq::Agent::from(cfg) }
    }
}

#[cfg(not(target_arch = "wasm32"))]
impl Transport for Ureq {
    fn post(&mut self, req: &HttpRequest, on_line: &mut dyn FnMut(&str)) -> Result<HttpResponse, String> {
        use std::io::BufRead;
        let mut r = self.agent.post(&req.url);
        for (k, v) in &req.headers {
            r = r.header(k.as_str(), v.as_str());
        }
        let mut resp = r.send_json(&req.body).map_err(|e| e.to_string())?;
        let status = resp.status().as_u16();
        let headers = resp.headers().iter().map(|(k, v)| (k.to_string(), v.to_str().unwrap_or("").to_string())).collect();
        let mut body = String::new();
        let reader = std::io::BufReader::new(resp.body_mut().as_reader());
        for line in reader.lines() {
            let line = line.map_err(|e| e.to_string())?;
            on_line(&line);
            body.push_str(&line);
            body.push('\n');
            if body.len() > 64 * 1024 * 1024 {
                return Err("reply too large".into());
            }
        }
        Ok(HttpResponse { status, headers, body })
    }
    fn get(&mut self, url: &str, headers: &[(String, String)]) -> Result<HttpResponse, String> {
        let mut r = self.agent.get(url);
        for (k, v) in headers {
            r = r.header(k.as_str(), v.as_str());
        }
        let mut resp = r.call().map_err(|e| e.to_string())?;
        let status = resp.status().as_u16();
        let body = resp.body_mut().read_to_string().map_err(|e| e.to_string())?;
        Ok(HttpResponse { status, headers: vec![], body })
    }
    fn sleep(&mut self, seconds: f64) {
        std::thread::sleep(std::time::Duration::from_secs_f64(seconds.clamp(0.0, 120.0)));
    }
}

/// Replays canned responses (tests, the evaluation harness without a provider).
#[derive(Default)]
pub struct Scripted {
    pub replies: std::collections::VecDeque<HttpResponse>,
    pub requests: Vec<HttpRequest>,
    pub slept: f64,
}

impl Scripted {
    pub fn push_json(&mut self, status: u16, body: Value) {
        self.replies.push_back(HttpResponse { status, headers: vec![], body: body.to_string() });
    }
}

impl Transport for Scripted {
    fn post(&mut self, req: &HttpRequest, on_line: &mut dyn FnMut(&str)) -> Result<HttpResponse, String> {
        self.requests.push(req.clone());
        let r = self.replies.pop_front().ok_or("no scripted reply left")?;
        for l in r.body.lines() {
            on_line(l);
        }
        Ok(r)
    }
    fn get(&mut self, _url: &str, _headers: &[(String, String)]) -> Result<HttpResponse, String> {
        self.replies.pop_front().ok_or_else(|| "no scripted reply left".into())
    }
    fn sleep(&mut self, seconds: f64) {
        self.slept += seconds;
    }
}
