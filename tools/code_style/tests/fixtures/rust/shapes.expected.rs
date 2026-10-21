#[derive(Clone, Copy)]
struct Pair {
    left: i32,
    right: i32,
}
trait Values {
    fn absent(&self);

    fn pair(&self) -> Pair {

        Pair { left: 1, right: 2 }

    }
}
/// preserves attached documentation.
#[cfg(not(any()))]
fn read(ok: bool) -> i32 {

    if !ok {
        return 0;
    }
    let value = || {

        let n = 2;
        n

    };
    value()

}

fn empty() {}

// safety: the caller supplies a valid pointer to an initialized i32.
unsafe fn pointed(pointer: *const i32) -> i32 {

    unsafe { *pointer }

}

fn literal() -> &'static str {

    r#"{
  keep  these spaces
}"#

}
macro_rules! exact { ($x:expr) => { fn generated() { $x } }; }
#[cfg(any())]
#[path = "untouched/owner.rs"]
mod owner;
#[cfg(any())]
include!("untouched/fragment.rs");
