/**begin flag value */
export function flag_value(value: unknown) {

  if (typeof value === "string") return value;
  if (value === undefined) return "undefined";

  return JSON.stringify(value) ?? String(value);

}

/**begin flag type */
export function flag_type(value: unknown) {

  if (value === null) return "null";
  if (Array.isArray(value)) return "array";

  return typeof value;

}

/**begin parse flag value */
export function parse_flag_value(value: string) {

  const trimmed = value.trim();

  if (!trimmed) return "";

  try {
    return JSON.parse(trimmed) as unknown;
  } catch {
    return value;
  }

}

/**begin valid flag value */
export function valid_flag_value(value: unknown) {

  return (

    typeof value === "boolean" ||
    (typeof value === "number" && Number.isInteger(value) && value >= -2_147_483_648 && value <= 4_294_967_295)

  );

}

/**begin valid flag name */
export function valid_flag_name(value: string) {

  return /^(?:D?F(?:Flag|Int|String|Log))[A-Za-z0-9_]+$/.test(value);

}
