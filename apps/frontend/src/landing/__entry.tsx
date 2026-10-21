import { lazy, Suspense } from "react";

const __Root                        = lazy(() => import("./shell/__root").then((module) => ({ default: module.__root })));
const __NotificationPage            = lazy(() =>
  import("./notifications/__notification_page").then((module) => ({ default: module.__notification_page }))
);
const __ViolenceDistrictPreviewPage = lazy(() =>
  import("./previews/__violence_district_preview_page").then((module) => ({
    default: module.__violence_district_preview_page
  }))
);
const __UniversalRadarPage          = lazy(() =>
  import("./radar/__page").then((module) => ({ default: module.__universal_radar_page }))
);

/**begin entry */
export function __entry() {

  const __path = window.location.pathname.replace(/\/+$/, "") || "/";
  const __view = new URLSearchParams(window.location.search).get("view");

  if (__view === "notifications") {
    return (

      <Suspense fallback={null}>
        <__NotificationPage />
      </Suspense>

    );
  }
  if (__view === "universal-radar") {
    return (

      <Suspense fallback={null}>
        <__UniversalRadarPage />
      </Suspense>

    );
  }
  if (__path === "/vd-preview") {
    return (

      <Suspense fallback={<main className="size-full bg-settings-full" />}>
        <__ViolenceDistrictPreviewPage />
      </Suspense>

    );
  }

  return (

    <Suspense fallback={null}>
      <__Root />
    </Suspense>

  );

}
