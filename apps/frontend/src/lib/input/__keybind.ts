/**begin get key code */
export function get_key_code(event: KeyboardEvent) {

  if (event.repeat) return 0;
  if (
    (event.ctrlKey || event.altKey || event.metaKey || event.shiftKey) &&
    !["Control", "Alt", "Meta", "Shift"].includes(event.key)
  )
    return 0;

  const __oem = (
    {
      Backquote: 0xC0,
      Backslash: 0xDC,
      BracketLeft: 0xDB,
      BracketRight: 0xDD,
      Comma: 0xBC,
      Equal: 0xBB,
      Minus: 0xBD,
      Period: 0xBE,
      Quote: 0xDE,
      Semicolon: 0xBA,
      Slash: 0xBF
    } as Record<string, number>
  )[event.code];

  if (__oem) return __oem;
  if (/^[a-z0-9 ]$/i.test(event.key)) return event.key.toUpperCase().charCodeAt(0);
  if (/^F(?:[1-9]|1[0-9]|2[0-4])$/.test(event.key)) return 111 + Number(event.key.slice(1));

  return (

    (
      {
        ArrowDown: 40,
        ArrowLeft: 37,
        ArrowRight: 39,
        ArrowUp: 38,
        Backspace: 8,
        Delete: 46,
        End: 35,
        Enter: 13,
        Home: 36,
        Insert: 45,
        PageDown: 34,
        PageUp: 33,
        Space: 32,
        Tab: 9
      } as Record<string, number>
    )[event.key] ??
    event.keyCode ??
    0

  );

}

/**begin get mouse code */
export function get_mouse_code(button: number) {

  return [1, 4, 2, 5, 6][button] ?? 0;

}

/**begin format key code */
export function format_key_code(value: number) {

  if (value === 0) return "Unbound";
  if (value === 1) return "Mouse1";
  if (value === 2) return "Mouse2";
  if (value === 4) return "Mouse3";
  if (value === 5) return "Mouse4";
  if (value === 6) return "Mouse5";
  if ((value >= 48 && value <= 57) || (value >= 65 && value <= 90)) return String.fromCharCode(value);
  if (value >= 112 && value <= 135) return `F${value - 111}`;

  return (

    (
      {
        8: "Backspace",
        9: "Tab",
        13: "Enter",
        32: "Space",
        33: "Page Up",
        34: "Page Down",
        35: "End",
        36: "Home",
        37: "Left",
        38: "Up",
        39: "Right",
        40: "Down",
        45: "Insert",
        46: "Delete",
        186: ";",
        187: "=",
        188: ",",
        189: "-",
        190: ".",
        191: "/",
        192: "`",
        219: "[",
        220: "\\",
        221: "]",
        222: "'"
      } as Record<number, string>
    )[value] ?? `VK ${value}`

  );

}
