import { useCallback, useEffect, useState } from "react";
import { authApi, type AuthState } from "@/entities/auth";
import { describeAuthError } from "./describe-error";

type AuthViewState = {
  auth: AuthState | null;
  error: string | null;
  isLoading: boolean;
};

const initialState: AuthViewState = {
  auth: null,
  error: null,
  isLoading: true,
};

export function useAuth() {
  const [state, setState] = useState<AuthViewState>(initialState);

  const run = useCallback(async (operation: () => Promise<AuthState>) => {
    setState((current) => ({ ...current, error: null, isLoading: true }));

    try {
      const auth = await operation();
      setState({ auth, error: null, isLoading: false });
    } catch (error) {
      setState((current) => ({
        ...current,
        error: describeAuthError(error),
        isLoading: false,
      }));
    }
  }, []);

  useEffect(() => {
    void run(authApi.getState);
  }, [run]);

  return {
    ...state,
    signIn: () => run(authApi.signIn),
    signOut: () => run(authApi.signOut),
    dismissError: () => setState((current) => ({ ...current, error: null })),
  };
}
