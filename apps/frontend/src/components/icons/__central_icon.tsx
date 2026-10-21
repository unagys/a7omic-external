import { get_icon, type icon_style } from "../../lib/icons/__services";

type central_icon_props = {
  class_name?: string;
  icon_name: string;
  icon_style?: icon_style;
  tint?: boolean;
};

/**begin central icon */
export function __central_icon({
  class_name = "size-5",
  icon_name,
  icon_style = "fill",
  tint = false
}: central_icon_props) {

  const __source = get_icon(icon_name, icon_style);

  if (tint) {
    return (

      <span
        aria-hidden = "true"
        className   = {`block shrink-0 bg-current ${class_name}`}
        style={{
          WebkitMaskImage: `url("${__source}")`,
          WebkitMaskPosition: "center",
          WebkitMaskRepeat: "no-repeat",
          WebkitMaskSize: "contain",
          maskImage: `url("${__source}")`,
          maskPosition: "center",
          maskRepeat: "no-repeat",
          maskSize: "contain"
        }}
      />

    );
  }

  return (

    <img
      alt         = ""
      aria-hidden = "true"
      className   = {`block shrink-0 brightness-0 invert ${class_name}`}
      draggable   = {false}
      src         = {__source}
    />

  );

}
