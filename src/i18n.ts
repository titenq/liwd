// LiWD - frontend internationalization (Phase 4).
//
// The initial language follows the user's system language when it is
// English, Brazilian Portuguese, or Spanish. Other languages fall back to
// English, and a language chosen in LiWD is persisted in local storage.

import i18n from "i18next";
import { initReactI18next } from "react-i18next";

export const supportedLanguages = [
  { code: "en", label: "English" },
  { code: "pt-BR", label: "Português (Brasil)" },
  { code: "es", label: "Español" },
] as const;

export type SupportedLanguage = (typeof supportedLanguages)[number]["code"];

const LANGUAGE_STORAGE_KEY = "liwd-language";

export function languageForSystemLanguages(
  systemLanguages: readonly string[],
): SupportedLanguage {
  for (const systemLanguage of systemLanguages) {
    const normalized = systemLanguage.replace("_", "-").toLowerCase();
    if (normalized === "pt" || normalized.startsWith("pt-")) {
      return "pt-BR";
    }
    if (normalized === "es" || normalized.startsWith("es-")) {
      return "es";
    }
    if (normalized === "en" || normalized.startsWith("en-")) {
      return "en";
    }
  }
  return "en";
}

export function hasSavedLanguage(): boolean {
  if (typeof window === "undefined") {
    return false;
  }

  try {
    const saved = window.localStorage.getItem(LANGUAGE_STORAGE_KEY);
    return supportedLanguages.some((language) => language.code === saved);
  } catch {
    return false;
  }
}

export function initialLanguage(): SupportedLanguage {
  if (typeof window === "undefined") {
    return "en";
  }

  try {
    const saved = window.localStorage.getItem(LANGUAGE_STORAGE_KEY);
    if (supportedLanguages.some((language) => language.code === saved)) {
      return saved as SupportedLanguage;
    }
  } catch {
    // Local storage may be unavailable; use the system language below.
  }

  const systemLanguages =
    window.navigator?.languages?.length > 0
      ? window.navigator.languages
      : [window.navigator?.language ?? "en"];
  return languageForSystemLanguages(systemLanguages);
}

export function saveLanguage(language: SupportedLanguage): void {
  try {
    window.localStorage.setItem(LANGUAGE_STORAGE_KEY, language);
  } catch {
    // The language still applies to this session.
  }
}

const resources = {
  en: {
    translation: {
      subtitle: "Linux in Windows Desktop",
      language: "Language",
      checkingWsl: "Checking WSL 2...",
      nextAction: "Next action:",
      defaultWslVersion: "Default WSL version:",
      unknown: "unknown",
      noDistros: "No WSL distributions found.",
      chooseDistro: "Choose your Linux",
      chooseDistroDetail: "Download and install inside Windows 11.",
      distroUnavailable: "This distribution is not available yet.",
      clickToEnter: "Click to enter",
      clickToInstall: "Click to install",
      olderVersionInstalled: "{{version}} installed",
      enterOlderVersion: "Continue with {{distro}}",
      replaceWithNewVersion: "Update to {{distro}}",
      replaceTitle: "Replace {{older}} with {{newer}}?",
      replaceWarning:
        "Replacing permanently deletes {{older}}, its files, and the programs installed inside it. Save anything important first. This cannot be undone.",
      openMyFiles: "Open my files",
      confirmReplace: "Replace and erase {{older}}",
      updateAvailable: "LiWD {{version}} is available.",
      downloadUpdate: "Download",
      continue: "Continue",
      createUser: "Create your Linux user",
      username: "Username",
      password: "Password",
      confirmPassword: "Confirm password",
      showPassword: "Show password",
      hidePassword: "Hide password",
      usernameHint:
        "1 to 32 characters: lowercase letters, numbers, - and _. Start with a letter or _.",
      passwordHint:
        "8 to 32 characters. Letters, numbers, spaces, and special characters are allowed.",
      desktopPasswordNote:
        "This password is also used to sign in to the Linux desktop.",
      installingLinux: "Installing {{distro}}...",
      installLinux: "Install Linux",
      converting: "Converting to WSL 2...",
      convert: "Convert to WSL 2",
      updatingWsl: "Updating WSL...",
      useWsl2Default: "Use WSL 2 by default",
      reboot:
        "Restart Windows to finish installing WSL 2, then open LiWD again.",
      blockedVirtualization:
        "Virtualization is disabled. Enable it in your computer's BIOS or UEFI settings, then open LiWD again.",
      startDesktopTitle: "Start your Linux desktop",
      passwordHelp:
        "Use the username and password you created during setup.",
      windowsFilesHelp:
        "Your Windows files are available inside Linux under /mnt/c.",
      startingDesktop: "Starting desktop...",
      login: "Log in",
      backToDistros: "Back to distributions",
      startDesktop: "Start desktop",
      uninstallTitle: "Uninstall LiWD",
      uninstall: "Uninstall {{distro}}",
      uninstallWarning:
        "This permanently deletes the LiWD Linux system and all files inside it. This cannot be undone.",
      uninstalling: "Uninstalling...",
      confirmUninstall: "Confirm uninstall",
      cancel: "Cancel",
      genericError: "Something went wrong. Try again.",
      stoppingDesktop: "Stopping desktop...",
      stopDesktop: "Stop desktop",
      installingWsl2: "Installing WSL 2...",
      installWsl2: "Install WSL 2",
      checkAgain: "Check again",
      validationUsername:
        "Username must start with a lowercase letter or underscore and contain only lowercase letters, digits, underscores, and hyphens.",
      validationReserved: "That username is reserved. Choose another one.",
      validationPasswordLength: "Password must be between 8 and 32 characters.",
      validationPasswordMismatch: "Passwords do not match.",
      detailReady: "LiWD is installed and ready under WSL 2.",
      detailImportDistro:
        "WSL 2 is available. LiWD can now install its Linux system.",
      detailConvertDistroToV2:
        "LiWD exists, but it is not running under WSL 2 yet.",
      detailSetDefaultVersion2:
        "WSL is available, but WSL 2 is not the default version yet.",
      detailInstallWsl2Elevated:
        "WSL 2 is probably not installed. LiWD can install it for you.",
      detailRebootToFinishWslInstall:
        "WSL 2 installation is pending. Restart Windows to finish it.",
      detailBlockedVirtualization:
        "Virtualization is disabled, so WSL 2 cannot start.",
      setupTitle: "Set up LiWD",
      ubuntuReady: "{{distro}} is ready.",
      checking: "Checking",
      ready: "Ready",
      blocked: "Blocked",
      attention: "Attention",
      setup: "Setup",
      configurations: "Configurations",
      configurationsUnavailable:
        "Configurations will be available after setup.",
      about: "About",
      aboutText:
        "Run a complete Linux desktop inside Windows, without setting up a conventional virtual machine.",
    },
  },
  "pt-BR": {
    translation: {
      subtitle: "Linux na Área de Trabalho do Windows",
      language: "Idioma",
      checkingWsl: "Verificando o WSL 2...",
      nextAction: "Próxima ação:",
      defaultWslVersion: "Versão padrão do WSL:",
      unknown: "desconhecida",
      noDistros: "Nenhuma distribuição WSL encontrada.",
      chooseDistro: "Escolha seu Linux",
      chooseDistroDetail: "Baixe e instale dentro do Windows 11.",
      distroUnavailable: "Esta distribuição ainda não está disponível.",
      clickToEnter: "Clique para entrar",
      clickToInstall: "Clique para instalar",
      olderVersionInstalled: "{{version}} instalado",
      enterOlderVersion: "Continuar com {{distro}}",
      replaceWithNewVersion: "Atualizar para {{distro}}",
      replaceTitle: "Substituir o {{older}} pelo {{newer}}?",
      replaceWarning:
        "A substituição apaga permanentemente o {{older}}, seus arquivos e os programas instalados dentro dele. Salve o que for importante antes. Não é possível desfazer.",
      openMyFiles: "Abrir meus arquivos",
      confirmReplace: "Substituir e apagar o {{older}}",
      updateAvailable: "O LiWD {{version}} está disponível.",
      downloadUpdate: "Baixar",
      continue: "Continuar",
      createUser: "Crie seu usuário Linux",
      username: "Nome de usuário",
      password: "Senha",
      confirmPassword: "Confirmar senha",
      showPassword: "Mostrar senha",
      hidePassword: "Ocultar senha",
      usernameHint:
        "1 a 32 caracteres: letras minúsculas, números, - e _. Comece com letra ou _.",
      passwordHint:
        "8 a 32 caracteres. Letras, números, espaços e caracteres especiais são permitidos.",
      desktopPasswordNote:
        "Esta senha também é usada para entrar na área de trabalho Linux.",
      installingLinux: "Instalando o {{distro}}...",
      installLinux: "Instalar Linux",
      converting: "Convertendo para WSL 2...",
      convert: "Converter para WSL 2",
      updatingWsl: "Atualizando o WSL...",
      useWsl2Default: "Usar WSL 2 por padrão",
      reboot:
        "Reinicie o Windows para concluir a instalação do WSL 2 e abra o LiWD novamente.",
      blockedVirtualization:
        "A virtualização está desativada. Ative-a nas configurações de BIOS ou UEFI do computador e abra o LiWD novamente.",
      startDesktopTitle: "Inicie sua área de trabalho Linux",
      passwordHelp:
        "Use o nome de usuário e a senha criados durante a instalação.",
      windowsFilesHelp:
        "Seus arquivos do Windows estão disponíveis no Linux em /mnt/c.",
      startingDesktop: "Iniciando a área de trabalho...",
      login: "Entrar",
      backToDistros: "Voltar para as distribuições",
      startDesktop: "Iniciar área de trabalho",
      uninstallTitle: "Desinstalar o LiWD",
      uninstall: "Desinstalar o {{distro}}",
      uninstallWarning:
        "Isso apaga permanentemente o sistema Linux do LiWD e todos os arquivos dentro dele. Não é possível desfazer.",
      uninstalling: "Desinstalando...",
      confirmUninstall: "Confirmar desinstalação",
      cancel: "Cancelar",
      genericError: "Algo deu errado. Tente de novo.",
      stoppingDesktop: "Parando a área de trabalho...",
      stopDesktop: "Parar área de trabalho",
      installingWsl2: "Instalando o WSL 2...",
      installWsl2: "Instalar WSL 2",
      checkAgain: "Verificar novamente",
      validationUsername:
        "O nome de usuário deve começar com uma letra minúscula ou sublinhado e conter apenas letras minúsculas, dígitos, sublinhados e hífens.",
      validationReserved: "Esse nome de usuário é reservado. Escolha outro.",
      validationPasswordLength: "A senha deve ter de 8 a 32 caracteres.",
      validationPasswordMismatch: "As senhas não coincidem.",
      detailReady: "O LiWD está instalado e pronto no WSL 2.",
      detailImportDistro:
        "O WSL 2 está disponível. Agora o LiWD pode instalar seu sistema Linux.",
      detailConvertDistroToV2:
        "O LiWD existe, mas ainda não está rodando no WSL 2.",
      detailSetDefaultVersion2:
        "O WSL está disponível, mas o WSL 2 ainda não é a versão padrão.",
      detailInstallWsl2Elevated:
        "Provavelmente o WSL 2 não está instalado. O LiWD pode instalá-lo para você.",
      detailRebootToFinishWslInstall:
        "A instalação do WSL 2 está pendente. Reinicie o Windows para concluí-la.",
      detailBlockedVirtualization:
        "A virtualização está desativada, então o WSL 2 não pode iniciar.",
      setupTitle: "Configurar o LiWD",
      ubuntuReady: "O {{distro}} está pronto.",
      checking: "Verificando",
      ready: "Pronto",
      blocked: "Bloqueado",
      attention: "Atenção",
      setup: "Configuração",
      configurations: "Configurações",
      configurationsUnavailable:
        "As configurações estarão disponíveis após a instalação.",
      about: "Sobre",
      aboutText:
        "Rode um desktop Linux completo dentro do Windows, sem configurar uma máquina virtual convencional.",
    },
  },
  es: {
    translation: {
      subtitle: "Linux en el Escritorio de Windows",
      language: "Idioma",
      checkingWsl: "Comprobando WSL 2...",
      nextAction: "Siguiente acción:",
      defaultWslVersion: "Versión predeterminada de WSL:",
      unknown: "desconocida",
      noDistros: "No se encontraron distribuciones de WSL.",
      chooseDistro: "Elige tu Linux",
      chooseDistroDetail: "Descarga e instala dentro de Windows 11.",
      distroUnavailable: "Esta distribución aún no está disponible.",
      clickToEnter: "Haz clic para entrar",
      clickToInstall: "Haz clic para instalar",
      olderVersionInstalled: "{{version}} instalado",
      enterOlderVersion: "Continuar con {{distro}}",
      replaceWithNewVersion: "Actualizar a {{distro}}",
      replaceTitle: "¿Reemplazar {{older}} por {{newer}}?",
      replaceWarning:
        "El reemplazo elimina permanentemente {{older}}, sus archivos y los programas instalados en él. Guarda primero lo que sea importante. No se puede deshacer.",
      openMyFiles: "Abrir mis archivos",
      confirmReplace: "Reemplazar y borrar {{older}}",
      updateAvailable: "LiWD {{version}} está disponible.",
      downloadUpdate: "Descargar",
      continue: "Continuar",
      createUser: "Crea tu usuario de Linux",
      username: "Nombre de usuario",
      password: "Contraseña",
      confirmPassword: "Confirmar contraseña",
      showPassword: "Mostrar contraseña",
      hidePassword: "Ocultar contraseña",
      usernameHint:
        "1 a 32 caracteres: letras minúsculas, números, - y _. Empieza con una letra o _.",
      passwordHint:
        "8 a 32 caracteres. Se permiten letras, números, espacios y caracteres especiales.",
      desktopPasswordNote:
        "Esta contraseña también se usa para iniciar sesión en el escritorio Linux.",
      installingLinux: "Instalando {{distro}}...",
      installLinux: "Instalar Linux",
      converting: "Convirtiendo a WSL 2...",
      convert: "Convertir a WSL 2",
      updatingWsl: "Actualizando WSL...",
      useWsl2Default: "Usar WSL 2 de forma predeterminada",
      reboot:
        "Reinicia Windows para terminar de instalar WSL 2 y vuelve a abrir LiWD.",
      blockedVirtualization:
        "La virtualización está desactivada. Actívala en la configuración BIOS o UEFI de tu computadora y vuelve a abrir LiWD.",
      startDesktopTitle: "Inicia tu escritorio Linux",
      passwordHelp:
        "Usa el nombre de usuario y la contraseña que creaste durante la instalación.",
      windowsFilesHelp:
        "Tus archivos de Windows están disponibles en Linux en /mnt/c.",
      startingDesktop: "Iniciando el escritorio...",
      login: "Iniciar sesión",
      backToDistros: "Volver a las distribuciones",
      startDesktop: "Iniciar escritorio",
      uninstallTitle: "Desinstalar LiWD",
      uninstall: "Desinstalar {{distro}}",
      uninstallWarning:
        "Esto elimina permanentemente el sistema Linux de LiWD y todos los archivos que contiene. No se puede deshacer.",
      uninstalling: "Desinstalando...",
      confirmUninstall: "Confirmar desinstalación",
      cancel: "Cancelar",
      genericError: "Algo salió mal. Inténtalo de nuevo.",
      stoppingDesktop: "Deteniendo el escritorio...",
      stopDesktop: "Detener escritorio",
      installingWsl2: "Instalando WSL 2...",
      installWsl2: "Instalar WSL 2",
      checkAgain: "Comprobar de nuevo",
      validationUsername:
        "El nombre de usuario debe comenzar con una letra minúscula o un guion bajo y contener solo letras minúsculas, dígitos, guiones bajos y guiones.",
      validationReserved: "Ese nombre de usuario está reservado. Elige otro.",
      validationPasswordLength:
        "La contraseña debe tener de 8 a 32 caracteres.",
      validationPasswordMismatch: "Las contraseñas no coinciden.",
      detailReady: "LiWD está instalado y listo en WSL 2.",
      detailImportDistro:
        "WSL 2 está disponible. Ahora LiWD puede instalar su sistema Linux.",
      detailConvertDistroToV2:
        "LiWD existe, pero aún no se ejecuta en WSL 2.",
      detailSetDefaultVersion2:
        "WSL está disponible, pero WSL 2 aún no es la versión predeterminada.",
      detailInstallWsl2Elevated:
        "Probablemente WSL 2 no está instalado. LiWD puede instalarlo por ti.",
      detailRebootToFinishWslInstall:
        "La instalación de WSL 2 está pendiente. Reinicia Windows para terminarla.",
      detailBlockedVirtualization:
        "La virtualización está desactivada, así que WSL 2 no puede iniciarse.",
      setupTitle: "Configurar LiWD",
      ubuntuReady: "{{distro}} está listo.",
      checking: "Comprobando",
      ready: "Listo",
      blocked: "Bloqueado",
      attention: "Atención",
      setup: "Configuración",
      configurations: "Configuración",
      configurationsUnavailable:
        "La configuración estará disponible después de la instalación.",
      about: "Acerca de",
      aboutText:
        "Ejecuta un escritorio Linux completo dentro de Windows, sin configurar una máquina virtual convencional.",
    },
  },
};

void i18n.use(initReactI18next).init({
  resources,
  lng: initialLanguage(),
  fallbackLng: "en",
  interpolation: {
    escapeValue: false,
  },
});

export default i18n;
