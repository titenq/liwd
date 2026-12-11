import type { DistroId } from "./distros";
import archLogo from "./assets/distros/arch.svg";
import debianLogo from "./assets/distros/debian.svg";
import fedoraLogo from "./assets/distros/fedora.svg";
import kaliLogo from "./assets/distros/kali.svg";
import linuxMintLogo from "./assets/distros/linux-mint.svg";
import ubuntuLogo from "./assets/distros/ubuntu.svg";

export interface DistroCard {
  id: DistroId;
  name: string;
  version: string;
  logo: string;
  available: boolean;
}

export const distroCards: DistroCard[] = [
  {
    id: "ubuntu",
    name: "Ubuntu",
    version: "26.04",
    logo: ubuntuLogo,
    available: true,
  },
  {
    id: "debian",
    name: "Debian",
    version: "13.8",
    logo: debianLogo,
    available: false,
  },
  {
    id: "linux-mint",
    name: "Linux Mint",
    version: "22.3",
    logo: linuxMintLogo,
    available: false,
  },
  {
    id: "kali",
    name: "Kali Linux",
    version: "2026.3",
    logo: kaliLogo,
    available: false,
  },
  {
    id: "fedora",
    name: "Fedora",
    version: "45",
    logo: fedoraLogo,
    available: false,
  },
  {
    id: "arch",
    name: "Arch Linux",
    version: "Rolling",
    logo: archLogo,
    available: false,
  },
];
