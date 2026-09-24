# Internal input service

`InputSink::send_input` accepts an explicit `InputPress` on parry and spam requests.
This is a developer API, not an application setting or feature page.

- `InputPress::NoHold` submits down and up together in one `SendInput` batch. It does not schedule a release timer or add an intentional hold delay.
- `InputPress::Hold(Duration)` submits down immediately and schedules up on the interruptible release worker. The supplied duration is preserved.
- CPS, RPS, target selection, and parry timing belong to callers. The input service does not change those settings.
- An occupied device or busy input lock returns zero submitted events. No future press is queued, and another owner's hold is not silently released.
- `release` cancels owned holds. Partial batches retain release ownership until cleanup succeeds.

Blade Ball parry and spam callers explicitly use `NoHold`. Violence District retains its existing 16 ms hold. Explicit timed clicks keep their requested duration.

Example inside a caller using the existing `InputSink`:

```rust
input.send_input(InputRequest::Parry {
    mode: InputMode::External2,
    parry_type: ParryType::Keyboard,
    key: 0x46,
    press: InputPress::NoHold,
})?;
```

For a held press, pass `InputPress::Hold(Duration::from_millis(5))` instead.
