import type { App } from "vue";
import { setDialogAppContext } from "./createDialog";

export const DialogPlugin = {
  install(app: App) {
    setDialogAppContext(app);
  },
};
