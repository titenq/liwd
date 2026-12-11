// LiWD - frontend tests for system language selection and persistence.

import { afterEach, describe, expect, it, vi } from "vitest";
import { hasSavedLanguage, initialLanguage, saveLanguage } from "./i18n";

function stubLocalStorage(
  saved: string | null,
  systemLanguages: string[] = ["en-US"],
) {
  const getItem = vi.fn(() => saved);
  const setItem = vi.fn();
  vi.stubGlobal("window", {
    localStorage: { getItem, setItem },
    navigator: {
      language: systemLanguages[0],
      languages: systemLanguages,
    },
  });
  return { getItem, setItem };
}

describe("initialLanguage", () => {
  afterEach(() => {
    vi.unstubAllGlobals();
  });

  it("defaults to English when nothing is saved", () => {
    stubLocalStorage(null);

    expect(initialLanguage()).toBe("en");
  });

  it("returns a saved supported language", () => {
    stubLocalStorage("pt-BR");

    expect(initialLanguage()).toBe("pt-BR");
  });

  it("ignores an unsupported saved language", () => {
    stubLocalStorage("fr");

    expect(initialLanguage()).toBe("en");
  });

  it("selects Brazilian Portuguese from the Windows language", () => {
    stubLocalStorage(null, ["pt-BR", "en-US"]);

    expect(initialLanguage()).toBe("pt-BR");
  });

  it("selects Spanish from a regional Windows language", () => {
    stubLocalStorage(null, ["es-MX", "en-US"]);

    expect(initialLanguage()).toBe("es");
  });

  it("falls back to English for an unsupported Windows language", () => {
    stubLocalStorage(null, ["fr-FR"]);

    expect(initialLanguage()).toBe("en");
  });

  it("keeps a language chosen manually in LiWD", () => {
    stubLocalStorage("en", ["pt-BR"]);

    expect(initialLanguage()).toBe("en");
  });
});

describe("hasSavedLanguage", () => {
  afterEach(() => {
    vi.unstubAllGlobals();
  });

  it("is false when no language was chosen manually", () => {
    stubLocalStorage(null);

    expect(hasSavedLanguage()).toBe(false);
  });

  it("is true only for a supported saved language", () => {
    stubLocalStorage("pt-BR");
    expect(hasSavedLanguage()).toBe(true);

    stubLocalStorage("fr");
    expect(hasSavedLanguage()).toBe(false);
  });
});

describe("saveLanguage", () => {
  afterEach(() => {
    vi.unstubAllGlobals();
  });

  it("persists the chosen language", () => {
    const { setItem } = stubLocalStorage(null);

    saveLanguage("es");

    expect(setItem).toHaveBeenCalledTimes(1);
    expect(setItem).toHaveBeenCalledWith("liwd-language", "es");
  });
});
