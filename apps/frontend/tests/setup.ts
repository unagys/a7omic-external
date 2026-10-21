import "@testing-library/jest-dom/vitest";
import { cleanup } from "@testing-library/react";
import { afterAll, afterEach } from "vitest";

const __environment = globalThis as typeof globalThis & {
  jsdom?: { window: { localStorage: Storage; sessionStorage: Storage } };
};

if (__environment.jsdom) {
  // vitest 3 leaves node 25 storage globals in place instead of using jsdom storage.
  for (const key of ["localStorage", "sessionStorage"] as const) {
    const original = Object.getOwnPropertyDescriptor(globalThis, key);
    Object.defineProperty(globalThis, key, { configurable: true, value: __environment.jsdom.window[key] });
    afterAll(() => {

      if (original) Object.defineProperty(globalThis, key, original);
      else Reflect.deleteProperty(globalThis, key);

    });
  }
}

afterEach(() => cleanup());
