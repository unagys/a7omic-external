use super::*;

#[test]
fn control_requests_accept_plain_text() {

    let headers = request_headers(Operation::Start, None, None, false);
    assert!(headers.contains("\r\nContent-Type: text/plain; charset=utf-8\r\n"));
    assert!(headers.contains("\r\nAccept: text/plain\r\n"));
    assert!(!headers.contains("application/json"));

}
