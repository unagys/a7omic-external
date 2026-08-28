import { get_icon, type icon_style } from "../lib/__icon_services";

type central_icon_props = {

  class_name?: string;
  icon_name: string;
  icon_style?: icon_style;

};

/**begin central icon */
export function __CentralIcon({ class_name = "size-5", icon_name, icon_style = "reversed" }: central_icon_props) {

  return (

    <img
      alt=""
      aria-hidden="true"
      className={`block shrink-0 brightness-0 invert ${class_name}`}
      draggable={false}
      src={get_icon(icon_name, icon_style)}
    />

  );

}
