export type PerecixStatus = "default" | "ok" | "offline" | "loading" | "updating" | "warning" | "error" | "paused";

export class PerecixLogo extends HTMLElement {
  variant: "logo" | "mark" | "home" | "safe" | "notes";
  status: PerecixStatus;
  theme: "auto" | "light" | "dark";
  intro: boolean;
  /** Plays the intro from the start. */
  replay(): void;
}

declare global {
  interface HTMLElementTagNameMap { "perecix-logo": PerecixLogo }
  interface HTMLElementEventMap { introend: CustomEvent<void> }
}
