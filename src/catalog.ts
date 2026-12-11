import catalogJson from "./catalog.json";
import { parseDistroCatalog, type Distro } from "./distros";

export const distros: Distro[] =
  parseDistroCatalog(catalogJson)?.distros ?? [];
