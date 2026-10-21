import {
  __settings_card as __Card,
  __settings_group as __SettingsGroup,
  __settings_row as __Row
} from "../../components/layout/__settings_frame";
import { __value as __Value } from "./__settings_common";
import { use_auth_state } from "./__use_auth_state";

/**begin about page */
export function __about_page() {

  const auth = use_auth_state();

  return (

    <__SettingsGroup label="A7OMIC External">
      <__Card>
        <__Row label="Release">
          <__Value>{auth.state?.release_id ?? "Unavailable"}</__Value>
        </__Row>
        <__Row label="Build">
          <__Value>{auth.state?.build_id ?? "Unavailable"}</__Value>
        </__Row>
        <__Row label="Settings storage">
          <__Value>Local, atomic</__Value>
        </__Row>
      </__Card>
    </__SettingsGroup>

  );

}

/**begin design system page */
export function __design_system_page() {

  return (

    <__SettingsGroup description="This route is visible only in development builds." label="Design system">
      <__Card>
        <__Row label="Settings shell">
          <__Value>V2 dense</__Value>
        </__Row>
        <__Row label="Motion">
          <__Value>motion/react</__Value>
        </__Row>
      </__Card>
    </__SettingsGroup>

  );

}
