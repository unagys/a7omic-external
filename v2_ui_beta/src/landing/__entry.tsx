import { lazy, Suspense } from "react";

const __Root = lazy(() => import("./__root").then((module) => ({ default: module.__Root })));
const __NotificationPage = lazy(() => import("./__notification_page").then((module) => ({ default: module.__NotificationPage })));
const __ViolenceDistrictPreviewPage = lazy(() => import("./__violence_district_preview_page").then((module) => ({ default: module.__ViolenceDistrictPreviewPage })));
const __UniversalRadarPage = lazy(() => import("./__vd_radar_page").then((module) => ({ default: module.__UniversalRadarPage })));

/**begin entry */
export function __Entry() {

  const __path = window.location.pathname.replace(/\/+$/, "") || "/";
  const __view = new URLSearchParams(window.location.search).get("view");

  if (__view === "notifications") {
    return <Suspense fallback={null}><__NotificationPage /></Suspense>;
  }
  if (__view === "universal-radar") {
    return <Suspense fallback={null}><__UniversalRadarPage /></Suspense>;
  }
  if (__path === "/vd-preview") {
    return (

      <Suspense fallback={<main className="size-full bg-settings-full" />}>
        <__ViolenceDistrictPreviewPage />
      </Suspense>

    );
  }

  return <Suspense fallback={null}><__Root /></Suspense>;

}
