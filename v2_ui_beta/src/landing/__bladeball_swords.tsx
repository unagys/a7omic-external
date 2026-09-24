import { useState } from "react";

import {
  __SettingsSelect as __Select,
} from "../components/__settings_controls";
import {
  __SettingsCard as __Card,
  __SettingsGroup,
  __SettingsRow as __Row,
} from "../components/__settings_frame";
import __base_sword from "../assets/swords/__base_sword.png";
import __baseball_bat from "../assets/swords/__baseball_bat.png";
import __battle_axe from "../assets/swords/__battle_axe.png";

const __storage_key = "a7omic.bladeball.sword_preview";

const __swords = [

  { name: "Base Sword", image: __base_sword },
  { name: "Prince Blade", image: null },
  { name: "Battle Axe", image: __battle_axe },
  { name: "Baseball Bat", image: __baseball_bat },

] as const;

const __sword_images = Object.fromEntries(__swords.filter((sword) => sword.image).map((sword) => [sword.name, sword.image!])) as Record<string, string>;

function read_selection() {

  try {

    const name = window.localStorage.getItem(__storage_key);
    return __swords.find((sword) => sword.name === name)?.name ?? __swords[0].name;

  } catch {

    return __swords[0].name;

  }

}

/**begin blade ball sword preview */
export function __BladeBallSwords() {

  const [name, set_name] = useState(read_selection);

  function select_sword(next: string) {

    if (!__swords.some((item) => item.name === next)) return;
    set_name(next as typeof name);

    try {

      window.localStorage.setItem(__storage_key, next);

    } catch {

      // the preview still works when storage is unavailable.

    }

  }

  return (

    <div className="flex w-full flex-col gap-6" data-blade-ball-page="sword-preview" data-layout="grouped-rows">
      <__SettingsGroup label="Sword Preview">
        <__Card>
          <__Row label="Sword">
            <__Select label="Sword preview" on_change={select_sword} option_images={__sword_images} options={__swords.map((item) => item.name)} value={name} />
          </__Row>
        </__Card>
      </__SettingsGroup>
    </div>

  );

}
