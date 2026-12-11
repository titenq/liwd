// LiWD - embedded IronRDP viewer for the GNOME desktop.

import { useEffect, useRef } from "react";
import "@devolutions/iron-remote-desktop";
import type { UserInteraction } from "@devolutions/iron-remote-desktop";
import { Backend, init } from "@devolutions/iron-remote-desktop-rdp";
import type { DesktopConnection } from "./desktop";

interface DesktopViewerProps {
  username: string;
  password: string;
  connection: DesktopConnection;
  onDisconnect?: () => void;
}

export default function DesktopViewer({
  username,
  password,
  connection,
  onDisconnect,
}: DesktopViewerProps) {
  const containerRef = useRef<HTMLDivElement>(null);
  const disconnectRef = useRef(onDisconnect);
  disconnectRef.current = onDisconnect;

  useEffect(() => {
    const container = containerRef.current;
    if (!container) return;

    let interaction: UserInteraction | undefined;
    let cancelled = false;

    const element = document.createElement("iron-remote-desktop") as HTMLElement & {
      module: unknown;
      scale: string;
    };
    element.module = Backend;
    element.scale = "fit";
    element.style.width = "100%";
    element.style.height = "100%";

    const onReady = async (event: Event) => {
      const detail = (event as CustomEvent<{ irgUserInteraction: UserInteraction }>).detail;
      interaction = detail.irgUserInteraction;
      try {
        await init("info");
        const config = interaction
          .configBuilder()
          .withUsername(username)
          .withPassword(password)
          .withDestination(connection.destination)
          .withProxyAddress(connection.proxyUrl)
          .withAuthToken(connection.proxyToken)
          .withDesktopSize({ width: 1280, height: 800 })
          .build();
        const session = await interaction.connect(config);
        if (!cancelled) {
          await session.run();
          if (!cancelled) disconnectRef.current?.();
        }
      } catch {
        if (!cancelled) disconnectRef.current?.();
      }
    };

    element.addEventListener("ready", onReady);
    container.appendChild(element);

    return () => {
      cancelled = true;
      element.removeEventListener("ready", onReady);
      interaction?.shutdown();
      element.remove();
    };
  }, [username, password, connection]);

  return (
    <div
      ref={containerRef}
      style={{ width: "100%", minHeight: 480, background: "#000" }}
    />
  );
}
