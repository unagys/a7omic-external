import type { MouseEvent } from "react";

import { __notification_host as __NotificationHost } from "../../components/feedback/__notifications";
import { use_hit_regions } from "../../lib/__window";

function block_context_menu(event: MouseEvent<HTMLDivElement>) {

  event.preventDefault();

}

/**begin notification page */
export function __notification_page() {

  use_hit_regions();

  return (

    <div className="size-full" data-context-menu-guard onContextMenu={block_context_menu}>
      <__NotificationHost />
    </div>

  );

}
