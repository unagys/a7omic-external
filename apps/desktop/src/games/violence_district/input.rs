use crate::auth_services::AuthService;
use crate::services::input::{InputDispatchReceipt, InputMode, InputPress, InputRequest, InputSink, WindowsInput};
use crate::settings::ParryType;

pub(crate) struct ViolenceDistrictInput {
    standard: WindowsInput,
}

impl ViolenceDistrictInput {
    pub(crate) fn new(auth: AuthService) -> Self {

        Self { standard: WindowsInput::with_auth(auth) }

    }

    pub(crate) fn send_key(&mut self, key: u16) -> Result<String, String> {

        match self.standard.send_input(InputRequest::Parry {
            press: InputPress::Hold(std::time::Duration::from_millis(16)),
            mode: InputMode::External2,
            parry_type: ParryType::Keyboard,
            key,
        })? {

            InputDispatchReceipt::Parry(receipt) => Ok(format!(
                "sent {}/{} keyboard events in {:.2} ms",
                receipt.sent, receipt.requested, receipt.dispatch_ms
            )),
            _ => Err("input dispatcher returned the wrong receipt".to_string()),

        }

    }

    pub(crate) fn send_left_mouse(&mut self) -> Result<String, String> {

        match self.standard.send_input(InputRequest::Parry {
            press: InputPress::Hold(std::time::Duration::from_millis(16)),
            mode: InputMode::External2,
            parry_type: ParryType::Mouse,
            key: 0,
        })? {

            InputDispatchReceipt::Parry(receipt) => Ok(format!(
                "sent {}/{} left mouse events in {:.2} ms",
                receipt.sent, receipt.requested, receipt.dispatch_ms
            )),
            _ => Err("input dispatcher returned the wrong receipt".to_string()),

        }

    }

    pub(crate) fn send_right_mouse(&mut self) -> Result<String, String> {

        self.standard.send_right_mouse()?;

        Ok("sent 2/2 right mouse events".to_string())

    }
}
