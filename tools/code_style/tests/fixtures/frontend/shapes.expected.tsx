import "./first";
import "./second";
import type { JSX } from "react";
const __a    = 1;
const __long = 2;
const __styles = {

  __dock: "unchanged value",
  __page: "other value"

} as const;
const __values = [

  "first long enough value for the array fixture",
  "second long enough value for the array fixture",
  "third long enough value for the array fixture"

];
const __text = `é😀 {
  keep  template spaces
}`;
/**begin panel */
export function __panel(ok: boolean): JSX.Element | null {

  if (!ok) {
    return null;
  }
  const click = () => {

    const value = __a + __long;
    console.log(value, __text, __values, __styles);

  };
  return (

    <button
      aria-label = "an intentionally long accessible label to exercise multiline JSX attributes"
      disabled   = {false}
      id         = "panel"
      onClick    = {click}
      title      = "literal title"
    >
      <span>keep  two spaces &amp; é😀</span>
    </button>

  );

}

/**begin next */
export function __next(): number {

  return 2;

}
