//! Wire-level tests: the client talks to a throw-away local HTTP server so
//! the **method, path and body** of every call are checked — not just the
//! parsing of the answer.
//!
//! These caught a real bug: `/get_all_gif_ads` is a `GET` endpoint, and the
//! client used to `POST` to it (the server answers 404/500 to that).

use std::io::{Read, Write};
use std::net::TcpListener;
use std::thread::JoinHandle;

use faras_rs::model::*;
use faras_rs::FarasClient;

/// Starts a one-shot HTTP server that answers with `response` and hands back
/// the request it received.
fn one_shot_server(response: String) -> (String, JoinHandle<String>) {
    let listener = TcpListener::bind("127.0.0.1:0").expect("bind");
    let addr = listener.local_addr().expect("addr");
    let handle = std::thread::spawn(move || {
        let (mut stream, _) = listener.accept().expect("accept");
        // The headers and the body can arrive in two packets — read until the
        // whole request (headers + Content-Length bytes) is there.
        let mut data: Vec<u8> = Vec::new();
        let mut buf = [0u8; 4096];
        loop {
            let n = stream.read(&mut buf).expect("read");
            if n == 0 {
                break;
            }
            data.extend_from_slice(&buf[..n]);
            let text = String::from_utf8_lossy(&data).to_string();
            let Some(head_end) = text.find("\r\n\r\n") else {
                continue;
            };
            let head = &text[..head_end];
            let content_length = head
                .lines()
                .find_map(|line| {
                    let (name, value) = line.split_once(':')?;
                    if name.trim().eq_ignore_ascii_case("content-length") {
                        value.trim().parse::<usize>().ok()
                    } else {
                        None
                    }
                })
                .unwrap_or(0);
            if data.len() >= head_end + 4 + content_length {
                break;
            }
        }
        let request = String::from_utf8_lossy(&data).to_string();
        stream.write_all(response.as_bytes()).expect("write");
        stream.flush().ok();
        request
    });
    (format!("http://{addr}"), handle)
}

fn json_response(body: &str) -> String {
    format!(
        "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
        body.len(),
        body
    )
}

fn request_line(request: &str) -> &str {
    request.lines().next().unwrap_or("")
}

fn body_of(request: &str) -> &str {
    match request.find("\r\n\r\n") {
        Some(i) => &request[i + 4..],
        None => "",
    }
}

#[test]
fn gif_ads_is_a_get_request() {
    let (base, server) = one_shot_server(json_response(r#"{"success":true,"gifs":[]}"#));
    let client = FarasClient::with_base(base);

    let gifs = client.gif_ads().expect("gif ads");
    assert!(gifs.success);

    let request = server.join().expect("join");
    assert!(
        request_line(&request).starts_with("GET /get_all_gif_ads"),
        "expected a GET, got: {}",
        request_line(&request)
    );
}

#[test]
fn delivery_types_posts_the_city_name() {
    let (base, server) = one_shot_server(json_response(r#"{"success":true,"type_data":[]}"#));
    let client = FarasClient::with_base(base);

    let res = client
        .delivery_types(&DeliveryTypesRequest::new("Dar es Salaam"))
        .expect("delivery types");
    assert!(res.success);

    let request = server.join().expect("join");
    assert!(
        request_line(&request).starts_with("POST /get_delivery_types"),
        "expected a POST, got: {}",
        request_line(&request)
    );
    assert_eq!(
        body_of(&request),
        r#"{"cityname":"Dar es Salaam"}"#,
        "unexpected body"
    );
}

#[test]
fn authenticated_calls_carry_the_token_and_the_user_id() {
    let (base, server) = one_shot_server(json_response(
        r#"{"success":true,"options":[{"name":"Cash","balance":0,"_id":null}],"wallet_balance":0,"currency":"Tsh"}"#,
    ));
    let client = FarasClient::with_base(base).with_session("TOKEN123", "USER456");

    let res = client.payment_methods().expect("payment methods");
    assert!(res.success);

    let request = server.join().expect("join");
    assert!(request_line(&request).starts_with("POST /get_payment_method"));
    let body = body_of(&request);
    assert!(body.contains(r#""token":"TOKEN123""#), "no token in {body}");
    assert!(
        body.contains(r#""user_id":"USER456""#),
        "no user id in {body}"
    );
}

#[test]
fn a_missing_session_never_reaches_the_network() {
    let client = FarasClient::with_base("http://127.0.0.1:1");
    let err = client
        .trip_fares(&TripFareRequest::new(
            "city",
            faras_rs::GeoPoint::new(-6.77, 39.22),
            faras_rs::GeoPoint::new(-6.77, 39.23),
        ))
        .expect_err("must not authenticate");
    assert!(matches!(err, faras_rs::Error::NotAuthenticated));
}

#[test]
fn api_errors_carry_the_code_and_the_description() {
    let (base, server) = one_shot_server(json_response(
        r#"{"success":false,"error_code":"451","error_description":"user_id parameter is missing."}"#,
    ));
    let client = FarasClient::with_base(base).with_session("t", "u");

    let err = client
        .payment_methods()
        .expect_err("success:false must become an error");
    match err {
        faras_rs::Error::Api { code, message } => {
            assert_eq!(code.as_deref(), Some("451"));
            assert_eq!(message.as_deref(), Some("user_id parameter is missing."));
        }
        other => panic!("unexpected error: {other}"),
    }
    let _ = server.join();
}
