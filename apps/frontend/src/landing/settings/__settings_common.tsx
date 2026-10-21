/**begin error text */
export function error_text(error: unknown) {

  return error instanceof Error ? error.message : String(error);

}

/**begin value */
export function __value({ children }: { children: string }) {

  return (

    <span className="max-w-[300px] truncate text-right text-[13px] leading-[18px] text-settings-text-secondary">
      {children}
    </span>

  );

}

/**begin unavailable */
export function __unavailable({ label = "Unavailable" }: { label?: string }) {

  return <span className="text-[13px] leading-[18px] text-settings-text-tertiary">{label}</span>;

}
