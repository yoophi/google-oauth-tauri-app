import { invoke } from "@tauri-apps/api/core";
import type { AuthState } from "./model";

export const authApi = {
  getState: () => invoke<AuthState>("get_auth_state"),
  signIn: () => invoke<AuthState>("sign_in_with_google"),
  signOut: () => invoke<AuthState>("sign_out"),
};

