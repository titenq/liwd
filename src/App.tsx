// LiWD | welcome, setup, and desktop screen.
//
// Shows the system assessment returned by the Rust backend. LiWD installs
// what is missing, creates the Linux user during registration, and embeds
// the desktop in this window through IronRDP when it is ready.

import {
  useCallback,
  useEffect,
  useState,
  type CSSProperties,
  type FormEvent,
} from "react";
import { getVersion } from "@tauri-apps/api/app";
import { listen } from "@tauri-apps/api/event";
import { useTranslation } from "react-i18next";
import {
  assessWsl,
  convertDistroToV2,
  downloadRootfs,
  importDistro,
  installWsl2,
  onInstallProgress,
  openDistroHome,
  isPackaged, openReleasesPage,
  setDefaultVersion2,
  uninstallDistro,
  windowsLanguages,
  type NextAction,
  type WslAssessment,
} from "./wsl";
import {
  startDesktop,
  stopDesktop,
  type DesktopConnection,
} from "./desktop";
import {
  hasSavedLanguage,
  languageForSystemLanguages,
  saveLanguage,
  supportedLanguages,
  type SupportedLanguage,
} from "./i18n";
import { distros } from "./catalog";
import { distroCards, type DistroCard } from "./distroCards";
import {
  installedDistroForCard,
  wslDistroName,
  type InstalledDistro,
} from "./distroInstall";
import type { DistroId } from "./distros";
import { fetchLatestVersion, isNewerVersion } from "./updateCheck";
import liwdMascot from "./assets/liwd-mascot.png";
import "./App.css";

const USERNAME_STORAGE_KEY = "liwd-username";

function saveUsername(username: string) {
  try {
    window.localStorage.setItem(USERNAME_STORAGE_KEY, username);
  } catch {
    // Prefill is a convenience only.
  }
}

function loadUsername(): string {
  try {
    return window.localStorage.getItem(USERNAME_STORAGE_KEY) ?? "";
  } catch {
    return "";
  }
}

function clearUsername() {
  try {
    window.localStorage.removeItem(USERNAME_STORAGE_KEY);
  } catch {
    // Ignore storage failures.
  }
}

const RESERVED_USERNAMES = new Set([
  "root",
  "liwduser",
  "nobody",
  "daemon",
  "systemd-network",
]);

const DETAIL_KEYS: Record<NextAction, string> = {
  Ready: "detailReady",
  ImportDistro: "detailImportDistro",
  ConvertDistroToV2: "detailConvertDistroToV2",
  SetDefaultVersion2: "detailSetDefaultVersion2",
  InstallWsl2Elevated: "detailInstallWsl2Elevated",
  RebootToFinishWslInstall: "detailRebootToFinishWslInstall",
  BlockedVirtualization: "detailBlockedVirtualization",
};

type ValidationErrorKey =
  | "validationUsername"
  | "validationReserved"
  | "validationPasswordLength"
  | "validationPasswordMismatch";

type OpenMenu = "configurations" | "about" | null;

function validateSetup(
  username: string,
  password: string,
  confirmPassword: string,
): ValidationErrorKey | null {
  if (!/^[a-z_][a-z0-9_-]{0,31}$/.test(username)) {
    return "validationUsername";
  }
  if (RESERVED_USERNAMES.has(username)) {
    return "validationReserved";
  }
  if (password.length < 8 || password.length > 32) {
    return "validationPasswordLength";
  }
  if (password !== confirmPassword) {
    return "validationPasswordMismatch";
  }
  return null;
}

function Flag({ code }: { code: SupportedLanguage }) {
  if (code === "pt-BR") {
    return (
      <svg aria-hidden="true" viewBox="0 0 48 48">
        <rect width="48" height="48" fill="#009739" />
        <polygon points="24,5 43,24 24,43 5,24" fill="#fedd00" />
        <circle cx="24" cy="24" r="9" fill="#012169" />
      </svg>
    );
  }

  if (code === "es") {
    return (
      <svg aria-hidden="true" viewBox="0 0 48 48">
        <rect width="48" height="48" fill="#aa151b" />
        <rect y="12" width="48" height="24" fill="#f1bf00" />
      </svg>
    );
  }

  return (
    <svg aria-hidden="true" viewBox="0 0 48 48">
      <rect width="48" height="48" fill="#ffffff" />
      {[0, 8, 16, 24, 32, 40].map((y) => (
        <rect key={y} y={y} width="48" height="4" fill="#b22234" />
      ))}
      <rect width="24" height="24" fill="#3c3b6e" />
      {[6, 12, 18].map((y) =>
        [5, 11, 17].map((x) => (
          <circle key={`${x}-${y}`} cx={x} cy={y} r="1.5" fill="#ffffff" />
        )),
      )}
    </svg>
  );
}

function EyeIcon({ visible }: { visible: boolean }) {
  return (
    <svg
      aria-hidden="true"
      fill="none"
      stroke="currentColor"
      strokeLinecap="round"
      strokeLinejoin="round"
      strokeWidth="1.8"
      viewBox="0 0 24 24"
    >
      <path d="M2.5 12S6 5.5 12 5.5 21.5 12 21.5 12 18 18.5 12 18.5 2.5 12 2.5 12Z" />
      <circle cx="12" cy="12" r="3" />
      {!visible && <path d="M4 4l16 16" />}
    </svg>
  );
}


// Backend errors arrive in English. Show them only when the interface
// is in English; otherwise show a localized generic message instead of
// mixing languages on screen.
function errorMessage(err: unknown, language: string, fallback: string): string {
  const message = err instanceof Error ? err.message : String(err);
  if (language === "en") {
    return message;
  }
  // Messages already localized by the backend pass through.
  if (/[áàâãéêíóôõúçñ¡¿]/i.test(message)) {
    return message;
  }
  return fallback;
}

function App() {
  const { t, i18n } = useTranslation();
  const [assessment, setAssessment] = useState<WslAssessment | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [loading, setLoading] = useState(true);
  const [installing, setInstalling] = useState(false);
  const [username, setUsername] = useState(loadUsername);
  const [password, setPassword] = useState("");
  const [confirmPassword, setConfirmPassword] = useState("");
  const [showPassword, setShowPassword] = useState(false);
  const [importing, setImporting] = useState(false);
  const [installPercent, setInstallPercent] = useState<number | null>(null);
  const [repairing, setRepairing] = useState(false);
  const [desktopRunning, setDesktopRunning] = useState(false);
  const [, setConnection] = useState<DesktopConnection | null>(null);
  const [startingDesktop, setStartingDesktop] = useState(false);
  const [stoppingDesktop, setStoppingDesktop] = useState(false);
  const [uninstalling, setUninstalling] = useState(false);
  const [confirmingUninstall, setConfirmingUninstall] = useState(false);
  const [pendingUninstall, setPendingUninstall] = useState<{
    name: string;
    label: string;
  } | null>(null);
  const [openMenu, setOpenMenu] = useState<OpenMenu>(null);
  const [appVersion, setAppVersion] = useState("0.3.0");
  const [updateVersion, setUpdateVersion] = useState<string | null>(null);
  const [selectedDistroId, setSelectedDistroId] =
    useState<DistroId>("ubuntu");
  const [distroChosen, setDistroChosen] = useState(false);
  const [showLogin, setShowLogin] = useState(false);
  const [enteringDistroName, setEnteringDistroName] = useState<
    string | null
  >(null);
  const [enteringVersion, setEnteringVersion] = useState<string | null>(
    null,
  );
  // Older installed version waiting on the enter-or-replace choice, then
  // on the erase warning. replacingName is set only after the warning
  // is confirmed: the old system is uninstalled in setup(), after the
  // new rootfs download is verified, never before.
  const [pendingReplace, setPendingReplace] = useState<{
    card: DistroCard;
    installed: InstalledDistro;
    warned: boolean;
  } | null>(null);
  const [replacingName, setReplacingName] = useState<string | null>(null);

  // Passwords are never kept between screens or distributions. Only
  // the username is remembered, for prefill.
  const clearPasswords = useCallback(() => {
    setPassword("");
    setConfirmPassword("");
    setShowPassword(false);
  }, []);

  const check = useCallback(async () => {
    setLoading(true);
    setError(null);
    try {
      setAssessment(await assessWsl());
    } catch (err) {
      setError(errorMessage(err, i18n.language, t("genericError")));
    } finally {
      setLoading(false);
    }
  }, []);

  useEffect(() => {
    void check();
  }, [check]);

  useEffect(() => {
    if (hasSavedLanguage()) {
      return;
    }

    void windowsLanguages()
      .then((languages) => {
        if (languages.length > 0) {
          void i18n.changeLanguage(languageForSystemLanguages(languages));
        }
      })
      .catch(() => {
        // Keep the language selected from the WebView as a fallback.
      });
  }, [i18n]);

  useEffect(() => {
    let unlisten: (() => void) | undefined;
    void listen("desktop-disconnected", () => {
      setDesktopRunning(false);
      setConnection(null);
      setShowLogin(false);
      clearPasswords();
    }).then((fn) => {
      unlisten = fn;
    });
    return () => unlisten?.();
  }, [clearPasswords]);

  useEffect(() => {
    void getVersion()
      .then(async (version) => {
        setAppVersion(version);
        if (await isPackaged().catch(() => false)) {
          return;
        }
        const latest = await fetchLatestVersion();
        if (latest && isNewerVersion(version, latest)) {
          setUpdateVersion(latest);
        }
      })
      .catch(() => {
        // Keep the fallback version shown in About. The update check
        // is best effort and never blocks the app.
      });
  }, []);

  const install = useCallback(async () => {
    setInstalling(true);
    setError(null);
    try {
      await installWsl2();
      await check();
    } catch (err) {
      setError(errorMessage(err, i18n.language, t("genericError")));
    } finally {
      setInstalling(false);
    }
  }, [check]);

  const setup = useCallback(
    async (event: FormEvent<HTMLFormElement>) => {
      event.preventDefault();

      const validationError = validateSetup(
        username,
        password,
        confirmPassword,
      );
      if (validationError) {
        setError(t(validationError));
        return;
      }

      setImporting(true);
      setInstallPercent(0);
      setError(null);
      let stopListening: (() => void) | undefined;
      try {
        try {
          stopListening = await onInstallProgress((progress) => {
            setInstallPercent(progress.percent);
          });
        } catch {
          // Progress is feedback only. A listener failure must not
          // block the installation itself.
        }
        const language =
          supportedLanguages.find((item) => item.code === i18n.language)
            ?.code ?? "en";
        const distro = distros.find(
          (item) => item.id === selectedDistroId,
        );
        if (!distro) {
          throw new Error(t("distroUnavailable"));
        }
        const rootfsPath = await downloadRootfs(distro, language);
        const distroName = wslDistroName(distro.id, distro.version);
        if (replacingName) {
          await uninstallDistro(replacingName);
          setReplacingName(null);
        }
        saveUsername(username);
        await importDistro(
          username,
          password,
          language,
          rootfsPath,
          distroName,
        );
        clearPasswords();
        setEnteringDistroName(distroName);
        setEnteringVersion(distro.version);
        await check();
      } catch (err) {
        setError(errorMessage(err, i18n.language, t("genericError")));
      } finally {
        stopListening?.();
        setInstallPercent(null);
        setImporting(false);
      }
    },
    [
      check,
      clearPasswords,
      confirmPassword,
      password,
      replacingName,
      selectedDistroId,
      t,
      username,
    ],
  );

  const repair = useCallback(
    async (action: () => Promise<void>) => {
      setRepairing(true);
      setError(null);
      try {
        await action();
        await check();
      } catch (err) {
        setError(errorMessage(err, i18n.language, t("genericError")));
      } finally {
        setRepairing(false);
      }
    },
    [check],
  );

  const start = useCallback(
    async (event: FormEvent<HTMLFormElement>) => {
      event.preventDefault();
      if (
        (selectedDistroId === "debian" || selectedDistroId === "kali" || selectedDistroId === "fedora" || selectedDistroId === "arch" || selectedDistroId === "linux-mint") &&
        !showLogin
      ) {
        setShowLogin(true);
        return;
      }

      setStartingDesktop(true);
      setError(null);
      saveUsername(username);
      try {
        setConnection(
          await startDesktop(username, password, enteringDistroName ?? "LiWD"),
        );
        setDesktopRunning(true);
        setOpenMenu(null);
        clearPasswords();
      } catch (err) {
        setError(errorMessage(err, i18n.language, t("genericError")));
      } finally {
        setStartingDesktop(false);
      }
    },
    [clearPasswords, enteringDistroName, password, selectedDistroId, showLogin, username],
  );

  const stop = useCallback(async () => {
    setStoppingDesktop(true);
    setError(null);
    try {
      await stopDesktop();
      setDesktopRunning(false);
      setConnection(null);
      clearPasswords();
      setShowLogin(false);
    } catch (err) {
      setError(errorMessage(err, i18n.language, t("genericError")));
    } finally {
      setStoppingDesktop(false);
    }
  }, [clearPasswords]);

  const uninstall = useCallback(async () => {
    setUninstalling(true);
    setError(null);
    try {
      await uninstallDistro(enteringDistroName ?? "LiWD");
      clearUsername();
      setUsername("");
      setConfirmingUninstall(false);
      setPassword("");
      setOpenMenu(null);
      setEnteringDistroName(null);
      setDistroChosen(false);
      await check();
    } catch (err) {
      setError(errorMessage(err, i18n.language, t("genericError")));
    } finally {
      setUninstalling(false);
    }
  }, [check, enteringDistroName]);

  const busy =
    loading ||
    installing ||
    importing ||
    repairing ||
    startingDesktop ||
    stoppingDesktop ||
    uninstalling ||
    desktopRunning;

  const nextAction = assessment?.nextAction;
  const isReady = nextAction === "Ready" && enteringDistroName !== null;
  const isBlocked = nextAction === "BlockedVirtualization";
  const needsAttention =
    nextAction === "ConvertDistroToV2" ||
    nextAction === "SetDefaultVersion2" ||
    nextAction === "RebootToFinishWslInstall" ||
    nextAction === "InstallWsl2Elevated";

  const selectedCard = distroCards.find(
    (card) => card.id === selectedDistroId,
  );
  const selectedDistroLabel = selectedCard
    ? `${selectedCard.name} ${enteringVersion ?? selectedCard.version}`
    : "Linux";

  const heading = isReady
    ? t("startDesktopTitle")
    : nextAction === "ImportDistro"
      ? t("createUser")
      : t("setupTitle", { defaultValue: "Set up LiWD" });

  const subheading = isReady
    ? ""
    : loading
      ? t("checkingWsl")
      : assessment
        ? t(DETAIL_KEYS[assessment.nextAction])
        : t("checkingWsl");

  const statusLabel = loading
    ? t("checking", { defaultValue: "Checking" })
    : isReady
      ? t("ready", { defaultValue: "Ready" })
      : isBlocked
        ? t("blocked", { defaultValue: "Blocked" })
        : needsAttention
          ? t("attention", { defaultValue: "Attention" })
          : t("setup", { defaultValue: "Setup" });

  const statusClass = loading
    ? "status-card checking"
    : isBlocked
      ? "status-card blocked"
      : needsAttention
        ? "status-card attention"
        : "status-card";

  const toggleMenu = (menu: Exclude<OpenMenu, null>) => {
    setOpenMenu((current) => (current === menu ? null : menu));
    if (menu !== "configurations") {
      setConfirmingUninstall(false);
    }
  };

  return (
    <div className="app-shell">
      <nav className="app-menu" aria-label="LiWD">
          <div className="menu-wrap">
            <button
              aria-expanded={openMenu === "configurations"}
              className="menu-button"
              onClick={() => toggleMenu("configurations")}
              type="button"
            >
              {t("configurations", { defaultValue: "Configurations" })}
            </button>
            {openMenu === "configurations" && (
              <div className="menu-panel">
                {isReady && !desktopRunning ? (
                  confirmingUninstall ? (
                    <div className="menu-confirm">
                      <p>{t("uninstallWarning")}</p>
                      <button
                        className="menu-action danger"
                        disabled={uninstalling}
                        onClick={() => void uninstall()}
                        type="button"
                      >
                        {uninstalling
                          ? t("uninstalling")
                          : t("confirmUninstall")}
                      </button>
                      <button
                        className="menu-action"
                        disabled={uninstalling}
                        onClick={() => setConfirmingUninstall(false)}
                        type="button"
                      >
                        {t("cancel")}
                      </button>
                    </div>
                  ) : (
                    <button
                      className="menu-action danger"
                      disabled={busy}
                      onClick={() => setConfirmingUninstall(true)}
                      type="button"
                    >
                      {t("uninstall", {
                        distro: (() => {
                          const card = distroCards.find(
                            (item) => item.id === selectedDistroId,
                          );
                          return card
                            ? `${card.name} ${card.version}`
                            : "Linux";
                        })(),
                      })}
                    </button>
                  )
                ) : (
                  <p>
                    {t("configurationsUnavailable", {
                      defaultValue:
                        "Configurations will be available after setup.",
                    })}
                  </p>
                )}
              </div>
            )}
          </div>

          <div className="menu-wrap">
            <button
              aria-expanded={openMenu === "about"}
              className="menu-button"
              onClick={() => toggleMenu("about")}
              type="button"
            >
              {t("about", { defaultValue: "About" })}
            </button>
            {openMenu === "about" && (
              <div className="menu-panel">
                <p>
                  <strong>LiWD | Linux in Windows Desktop</strong>
                </p>
                <p>
                  {t("aboutText", {
                    defaultValue:
                      "Run a complete Linux desktop inside Windows, without setting up a conventional virtual machine.",
                  })}
                </p>
                <p className="about-version">Version {appVersion}</p>
                <p>{selectedDistroLabel}</p>
              </div>
            )}
          </div>
      </nav>

      {!desktopRunning && !distroChosen ? (
        <main className="app-main distro-picker">
          <section className="brand-panel" aria-label="LiWD">
            <div className="mascot-frame">
              <img alt="LiWD" className="mascot" src={liwdMascot} />
            </div>
            <p className="brand-name">LiWD</p>
            <p className="brand-subtitle">Linux in Windows Desktop</p>
            <p className="brand-tagline">Run Linux in Windows</p>
          </section>

          <section className="content-panel">
            {updateVersion && (
              <div className="update-banner" role="status">
                <span>
                  {t("updateAvailable", { version: updateVersion })}
                </span>
                <button
                  className="secondary-button"
                  onClick={() => void openReleasesPage()}
                  type="button"
                >
                  {t("downloadUpdate")}
                </button>
              </div>
            )}
            <div className="content-header">
              <div>
                <h1>
{t("chooseDistro")}
                </h1>
                <p>
{t("chooseDistroDetail")}
                </p>
              </div>
              <div
                aria-label={t("language")}
                className="language-picker"
                role="group"
              >
                {supportedLanguages.map((language) => (
                  <button
                    aria-label={language.label}
                    aria-pressed={i18n.language === language.code}
                    className={
                      i18n.language === language.code
                        ? "language-button selected"
                        : "language-button"
                    }
                    key={language.code}
                    onClick={() => {
                      saveLanguage(language.code);
                      void i18n.changeLanguage(language.code);
                    }}
                    title={language.label}
                    type="button"
                  >
                    <Flag code={language.code} />
                  </button>
                ))}
              </div>
            </div>

            <div className="distro-grid" role="group">
              {distroCards.map((card) => {
                const installed = installedDistroForCard(
                  card,
                  assessment?.distros.map((distro) => distro.name) ?? [],
                );
                const installedName = installed?.name;
                return (
                  <div className="distro-card-wrap" key={card.id}>
                  <button
                    className={
                      installed && !installed.isCurrent
                        ? "distro-card distro-card-older"
                        : "distro-card"
                    }
                    disabled={!card.available && !installedName}
                    onClick={() => {
                      clearPasswords();
                      setShowLogin(false);
                      if (installed && !installed.isCurrent) {
                        setPendingReplace({
                          card,
                          installed,
                          warned: false,
                        });
                        return;
                      }
                      setSelectedDistroId(card.id);
                      setEnteringDistroName(installedName ?? null);
                      setEnteringVersion(installed?.version ?? null);
                      setDistroChosen(true);
                    }}
                    type="button"
                  >
                    <img alt="" className="distro-logo" src={card.logo} />
                    <strong>{card.name}</strong>
                    <span>{card.version}</span>
                    {(card.available || installedName) &&
                      !(installed && !installed.isCurrent) && (
                        <small>
                          {installed?.isCurrent
                            ? t("clickToEnter")
                            : t("clickToInstall")}
                        </small>
                      )}
                  </button>
                  {installed && !installed.isCurrent && (
                    <div className="distro-card-actions">
                      <button
                        className="secondary-button"
                        onClick={() => {
                          clearPasswords();
                          setShowLogin(false);
                          setSelectedDistroId(card.id);
                          setEnteringDistroName(installed.name);
                          setEnteringVersion(installed.version);
                          setDistroChosen(true);
                        }}
                        type="button"
                      >
                        {t("enterOlderVersion", {
                          distro: `${card.name} ${installed.version}`,
                        })}
                      </button>
                      <button
                        className="primary-button"
                        onClick={() =>
                          setPendingReplace({ card, installed, warned: true })
                        }
                        type="button"
                      >
                        {t("replaceWithNewVersion", {
                          distro: `${card.name} ${card.version}`,
                        })}
                      </button>
                    </div>
                  )}
                  {installed && (
                    <button
                      aria-label={t("uninstall", {
                        distro: `${card.name} ${installed.version}`,
                      })}
                      className="distro-trash"
                      disabled={uninstalling}
                      onClick={() =>
                        setPendingUninstall({
                          name: installed.name,
                          label: `${card.name} ${installed.version}`,
                        })
                      }
                      type="button"
                    >
                      <svg aria-hidden="true" fill="none" height="16" stroke="currentColor" strokeWidth="2" viewBox="0 0 24 24" width="16"><path d="M3 6h18M8 6V4h8v2m1 0-1 14H8L7 6m4 4v6m4-6v6" /></svg>
                    </button>
                  )}
                  </div>
                );
              })}
            </div>
            {pendingReplace && !pendingReplace.warned && (
              <div className="modal-overlay" role="presentation">
                <div aria-modal="true" className="modal-card" role="dialog">
                  <h2>
                    {t("olderVersionInstalled", {
                      version: `${pendingReplace.card.name} ${pendingReplace.installed.version}`,
                    })}
                  </h2>
                  <div className="modal-actions">
                    <button
                      className="secondary-button"
                      onClick={() => setPendingReplace(null)}
                      type="button"
                    >
                      {t("cancel")}
                    </button>
                    <button
                      className="secondary-button"
                      onClick={() =>
                        setPendingReplace({ ...pendingReplace, warned: true })
                      }
                      type="button"
                    >
                      {t("replaceWithNewVersion", {
                        distro: `${pendingReplace.card.name} ${pendingReplace.card.version}`,
                      })}
                    </button>
                    <button
                      className="primary-button"
                      onClick={() => {
                        setSelectedDistroId(pendingReplace.card.id);
                        setEnteringDistroName(pendingReplace.installed.name);
                        setEnteringVersion(pendingReplace.installed.version);
                        setPendingReplace(null);
                        setDistroChosen(true);
                      }}
                      type="button"
                    >
                      {t("enterOlderVersion", {
                        distro: `${pendingReplace.card.name} ${pendingReplace.installed.version}`,
                      })}
                    </button>
                  </div>
                </div>
              </div>
            )}
            {pendingReplace && pendingReplace.warned && (
              <div className="modal-overlay" role="presentation">
                <div aria-modal="true" className="modal-card" role="dialog">
                  <h2>
                    {t("replaceTitle", {
                      older: `${pendingReplace.card.name} ${pendingReplace.installed.version}`,
                      newer: `${pendingReplace.card.name} ${pendingReplace.card.version}`,
                    })}
                  </h2>
                  <p>
                    {t("replaceWarning", {
                      older: `${pendingReplace.card.name} ${pendingReplace.installed.version}`,
                    })}
                  </p>
                  <div className="modal-actions">
                    <button
                      className="secondary-button"
                      onClick={() => setPendingReplace(null)}
                      type="button"
                    >
                      {t("cancel")}
                    </button>
                    <button
                      className="secondary-button"
                      onClick={() =>
                        void openDistroHome(
                          pendingReplace.installed.name,
                          /^[a-z_][a-z0-9_-]{0,31}$/.test(username)
                            ? username
                            : undefined,
                        )
                      }
                      type="button"
                    >
                      {t("openMyFiles")}
                    </button>
                    <button
                      className="danger-button"
                      onClick={() => {
                        setReplacingName(pendingReplace.installed.name);
                        setSelectedDistroId(pendingReplace.card.id);
                        setEnteringDistroName(null);
                        setEnteringVersion(null);
                        setPendingReplace(null);
                        setDistroChosen(true);
                      }}
                      type="button"
                    >
                      {t("confirmReplace", {
                        older: `${pendingReplace.card.name} ${pendingReplace.installed.version}`,
                      })}
                    </button>
                  </div>
                </div>
              </div>
            )}
            {pendingUninstall && (
              <div className="modal-overlay" role="presentation">
                <div
                  aria-modal="true"
                  className="modal-card"
                  role="dialog"
                >
                  <h2>
                    {t("uninstall", { distro: pendingUninstall.label })}
                  </h2>
                  <p>{t("uninstallWarning")}</p>
                  <div className="modal-actions">
                    <button
                      className="secondary-button"
                      disabled={uninstalling}
                      onClick={() => setPendingUninstall(null)}
                      type="button"
                    >
                      {t("cancel")}
                    </button>
                    <button
                      className="danger-button"
                      disabled={uninstalling}
                      onClick={() => {
                        setUninstalling(true);
                        void uninstallDistro(pendingUninstall.name)
                          .then(check)
                          .finally(() => {
                            setUninstalling(false);
                            setPendingUninstall(null);
                          });
                      }}
                      type="button"
                    >
                      {uninstalling
                        ? t("uninstalling")
                        : t("confirmUninstall")}
                    </button>
                  </div>
                </div>
              </div>
            )}

          </section>
        </main>
      ) : desktopRunning ? (
        <main className="desktop-view">
          <section className="desktop-frame">
          </section>
          <div className="desktop-toolbar">
            <p>{selectedDistroLabel}</p>
            <button
              className="secondary-button"
              disabled={stoppingDesktop}
              onClick={() => void stop()}
              type="button"
            >
              {stoppingDesktop ? t("stoppingDesktop") : t("stopDesktop")}
            </button>
          </div>
        </main>
      ) : (
        <main className="app-main">
          <section className="brand-panel" aria-label="LiWD">
            <div className="mascot-frame">
              <img alt="LiWD" className="mascot" src={liwdMascot} />
            </div>
            <p className="brand-name">LiWD</p>
            <p className="brand-subtitle">Linux in Windows Desktop</p>
            <p className="brand-tagline">Run Linux in Windows</p>
            <p className="brand-distro">{selectedDistroLabel}</p>
          </section>

          <section className="content-panel">
            <div className="content-header">
              <div>
                <h1>{heading}</h1>
                <p>{subheading}</p>
              </div>

              <div
                aria-label={t("language")}
                className="language-picker"
                role="group"
              >
                {supportedLanguages.map((language) => (
                  <button
                    aria-label={language.label}
                    aria-pressed={i18n.language === language.code}
                    className={
                      i18n.language === language.code
                        ? "language-button selected"
                        : "language-button"
                    }
                    key={language.code}
                    onClick={() => {
                      saveLanguage(language.code);
                      void i18n.changeLanguage(language.code);
                    }}
                    title={language.label}
                    type="button"
                  >
                    <Flag code={language.code} />
                  </button>
                ))}
              </div>
            </div>

            <div className={statusClass}>
              <span className="status-dot" />
              <strong>{statusLabel}</strong>
              <span>{selectedDistroLabel}</span>
            </div>

            {error && (
              <p className="alert" role="alert">
                {error}
              </p>
            )}

            {(nextAction === "ImportDistro" ||
              (nextAction === "Ready" && enteringDistroName === null)) && (
              <form
                className="form-grid"
                onSubmit={(event) => void setup(event)}
              >
                <label className="field">
                  {t("username")}
                  <input
                    autoComplete="username"
                    disabled={importing}
                    onChange={(event) => setUsername(event.target.value)}
                    maxLength={32}
                    placeholder="username"
                    required
                    value={username}
                  />
                  <span className="help-text">{t("usernameHint")}</span>
                </label>

                <label className="field">
                  {t("password")}
                  <span className="password-input-wrap">
                    <input
                      autoComplete="new-password"
                      disabled={importing}
                      maxLength={32}
                      minLength={8}
                      onChange={(event) => setPassword(event.target.value)}
                      placeholder="password"
                      required
                      type={showPassword ? "text" : "password"}
                      value={password}
                    />
                    <button
                      aria-label={t(
                        showPassword ? "hidePassword" : "showPassword",
                      )}
                      aria-pressed={showPassword}
                      className="password-visibility-button"
                      disabled={importing}
                      onClick={() => setShowPassword((visible) => !visible)}
                      type="button"
                    >
                      <EyeIcon visible={showPassword} />
                    </button>
                  </span>
                  <span className="help-text">{t("passwordHint")}</span>
                </label>

                <label className="field">
                  {t("confirmPassword")}
                  <input
                    autoComplete="new-password"
                    disabled={importing}
                    maxLength={32}
                    minLength={8}
                    onChange={(event) =>
                      setConfirmPassword(event.target.value)
                    }
                    placeholder="password"
                    required
                    type={showPassword ? "text" : "password"}
                    value={confirmPassword}
                  />
                </label>

                <p className="help-text">{t("desktopPasswordNote")}</p>

                <div className="single-action">
                  <button
                    aria-busy={importing}
                    className={
                      importing
                        ? "primary-button progress-button"
                        : "primary-button"
                    }
                    disabled={busy}
                    style={
                      importing
                        ? ({
                            "--install-percent": `${installPercent ?? 0}%`,
                          } as CSSProperties)
                        : undefined
                    }
                    type="submit"
                  >
                    <span>
                      {importing
                        ? `${t("installingLinux", {
                            distro: (() => {
                              const card = distroCards.find(
                                (item) => item.id === selectedDistroId,
                              );
                              return card
                                ? `${card.name} ${card.version}`
                                : "Linux";
                            })(),
                          })} ${installPercent ?? 0}%`
                        : t("installLinux")}
                    </span>
                  </button>
                </div>
              </form>
            )}

            {isReady && (
              <form
                className="form-grid"
                onSubmit={(event) => void start(event)}
              >
                <p className="help-text">{t("windowsFilesHelp")}</p>
                {selectedCard && (
                  <div className="ready-distro">
                    <img
                      alt={selectedDistroLabel}
                      className={`ready-distro-logo ready-distro-logo-${selectedDistroId}`}
                      src={selectedCard.logo}
                    />
                    <strong>{selectedDistroLabel}</strong>
                  </div>
                )}

                <div className="single-action">
                  <button
                    className={
                      startingDesktop
                        ? "primary-button starting-button"
                        : "primary-button"
                    }
                    disabled={busy}
                    type="submit"
                  >
                    {startingDesktop
                      ? t("startingDesktop")
                      : `▶  ${t("startDesktop")}`}
                  </button>
                  <button
                    className="secondary-button"
                    disabled={busy}
                    onClick={() => {
                      clearPasswords();
                      setShowLogin(false);
                      setEnteringDistroName(null);
                      setEnteringVersion(null);
                      setReplacingName(null);
                      setDistroChosen(false);
                    }}
                    type="button"
                  >
                    {t("backToDistros")}
                  </button>
                </div>
              </form>
            )}

            {nextAction === "ConvertDistroToV2" && (
              <div className="single-action">
                <button
                  className="primary-button"
                  disabled={busy}
                  onClick={() => void repair(convertDistroToV2)}
                  type="button"
                >
                  {repairing ? t("converting") : t("convert")}
                </button>
                <button
                  className="secondary-button"
                  disabled={busy}
                  onClick={() => void check()}
                  type="button"
                >
                  {t("checkAgain")}
                </button>
              </div>
            )}

            {nextAction === "SetDefaultVersion2" && (
              <div className="single-action">
                <button
                  className="primary-button"
                  disabled={busy}
                  onClick={() => void repair(setDefaultVersion2)}
                  type="button"
                >
                  {repairing ? t("updatingWsl") : t("useWsl2Default")}
                </button>
                <button
                  className="secondary-button"
                  disabled={busy}
                  onClick={() => void check()}
                  type="button"
                >
                  {t("checkAgain")}
                </button>
              </div>
            )}

            {nextAction === "InstallWsl2Elevated" && (
              <div className="single-action">
                <button
                  className="primary-button"
                  disabled={busy}
                  onClick={() => void install()}
                  type="button"
                >
                  {installing ? t("installingWsl2") : t("installWsl2")}
                </button>
                <button
                  className="secondary-button"
                  disabled={busy}
                  onClick={() => void check()}
                  type="button"
                >
                  {t("checkAgain")}
                </button>
              </div>
            )}

            {(nextAction === "RebootToFinishWslInstall" ||
              nextAction === "BlockedVirtualization") && (
              <>
                <p className="help-text">
                  {nextAction === "RebootToFinishWslInstall"
                    ? t("reboot")
                    : t("blockedVirtualization")}
                </p>
                <div className="single-action">
                  <button
                    className="secondary-button"
                    disabled={busy}
                    onClick={() => void check()}
                    type="button"
                  >
                    {t("checkAgain")}
                  </button>
                </div>
              </>
            )}
          </section>
        </main>
      )}
      {showLogin && isReady && (
        <div className={`login-screen login-${selectedDistroId}`}>
          <form className="login-card" onSubmit={(event) => void start(event)}>
            {selectedCard && <img alt={selectedDistroLabel} className="login-logo" src={selectedCard.logo} />}
            <strong className="login-distro">{selectedDistroLabel}</strong>
            <input
              autoComplete="username"
              autoFocus={!username}
              onChange={(event) => setUsername(event.target.value)}
              placeholder={t("username")}
              value={username}
            />
            <input
              autoComplete="current-password"
              autoFocus={Boolean(username)}
              onChange={(event) => setPassword(event.target.value)}
              placeholder={t("password")}
              type="password"
              value={password}
            />
            <button className="login-button" disabled={busy} type="submit">
              {startingDesktop ? t("startingDesktop") : t("login")}
            </button>
            <button
              className="login-back"
              onClick={() => {
                clearPasswords();
                setShowLogin(false);
              }}
              type="button"
            >
              ←
            </button>
          </form>
        </div>
      )}
    </div>
  );
}

export default App;
