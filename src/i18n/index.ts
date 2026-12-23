// i18next with every catalog folder of the build, and the choice of the
// first language. `main.tsx` calls `startI18n` and renders after it, so the
// app never paints in one language and then changes to another.
import i18n from "i18next";
import { initReactI18next } from "react-i18next";

import { commands } from "@/bindings";
import {
  availableLanguages,
  DEFAULT_LANGUAGE,
  resolveFirstLanguage,
  storedLanguage,
  type AppLanguage,
} from "@/lib/languages";
import { useAppStore } from "@/stores/appStore";

/** `src/locales/<code>/<namespace>.json`. en-US holds only the keys whose
 * text differs from en-GB; every other key falls back to en-GB. */
const CATALOGS = import.meta.glob<Record<string, unknown>>("../locales/*/*.json", {
  eager: true,
  import: "default",
});

const resources: Record<string, Record<string, Record<string, unknown>>> = {};
const namespaces = new Set<string>();
for (const [path, catalog] of Object.entries(CATALOGS)) {
  const [code, file] = path.split("/").slice(-2);
  const namespace = file.replace(/\.json$/, "");
  (resources[code] ??= {})[namespace] = catalog;
  namespaces.add(namespace);
}

/** The key of the language cache of 1.1.0. It stays equal to the choice. */
const CACHE_KEY = "i18nextLng";

void i18n.use(initReactI18next).init({
  lng: DEFAULT_LANGUAGE,
  fallbackLng: DEFAULT_LANGUAGE,
  supportedLngs: availableLanguages().map((language) => language.code),
  interpolation: { escapeValue: false },
  resources,
  ns: [...namespaces],
  defaultNS: "common",
  initAsync: false,
});

function cachedLanguage(): string | null {
  try {
    return localStorage.getItem(CACHE_KEY);
  } catch {
    return null;
  }
}

function cacheLanguage(language: AppLanguage | null): void {
  try {
    if (language === null) localStorage.removeItem(CACHE_KEY);
    else localStorage.setItem(CACHE_KEY, language);
  } catch {
    // Storage refused the write: the language holds for this run.
  }
}

/** How long the start waits for `start_language` before it takes the next
 * source. The app paints nothing until the language is set. */
const SETUP_LANGUAGE_WAIT_MS = 2000;

async function askSetupLanguage(): Promise<string | null> {
  try {
    const result = await commands.startLanguage();
    return result.status === "ok" ? result.data : null;
  } catch {
    return null;
  }
}

/** `start_language` of `settings.json`; `null` when it cannot be read in time.
 * A later answer has no effect. */
function setupLanguage(): Promise<string | null> {
  const tooLate = new Promise<null>((resolve) => setTimeout(resolve, SETUP_LANGUAGE_WAIT_MS, null));
  return Promise.race([askSetupLanguage(), tooLate]);
}

/** Sets the first language: the stored choice, then the setup's choice, then
 * the browser, then en-GB. Only a choice of the user is stored (his own, or
 * the one in the setup). A browser guess and a language with no folder yet
 * are not, so a later version can still show that language. */
export async function startI18n(): Promise<void> {
  const browser = navigator.languages;
  const stored =
    storedLanguage(useAppStore.getState().language, browser) ??
    storedLanguage(cachedLanguage(), browser);
  const startLanguage = stored === null ? await setupLanguage() : null;
  const language = resolveFirstLanguage({ stored, startLanguage, browser });
  const choice = stored !== null || language === startLanguage ? language : null;
  await i18n.changeLanguage(language);
  useAppStore.setState({ language: choice });
  cacheLanguage(choice);
}

useAppStore.subscribe((state, previous) => {
  if (state.language === null || state.language === previous.language) return;
  void i18n.changeLanguage(state.language);
  cacheLanguage(state.language);
});

export default i18n;
