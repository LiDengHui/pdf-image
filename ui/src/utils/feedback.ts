import {
  showMessage,
  showNotification,
  type GlassMessageType,
  type GlassNotificationOptions,
} from "@dhlx/glass-ui";
import { isThemeDark } from "./appearance";

const theme = () => (isThemeDark.value ? "dark" : "light");

function message(message: string, type: GlassMessageType) {
  return showMessage({ message, type, glassTheme: theme() });
}

export const toast = {
  success: (text: string) => message(text, "success"),
  warning: (text: string) => message(text, "warning"),
  error: (text: string) => message(text, "error"),
  info: (text: string) => message(text, "info"),
};

export function notify(options: GlassNotificationOptions) {
  return showNotification({ glassTheme: theme(), ...options });
}
