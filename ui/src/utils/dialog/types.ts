export interface ConfirmOptions {
  title?: string;
  content?: string;
  width?: string;
  confirmText?: string;
  cancelText?: string;
  type?: "info" | "warning" | "error";
}

export interface FormOptions {
  title?: string;
  label?: string;
  placeholder?: string;
  defaultValue?: string;
}

export interface NestedOptions {
  title?: string;
  content?: string;
}
