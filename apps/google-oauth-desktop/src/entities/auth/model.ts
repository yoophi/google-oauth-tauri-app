export type UserProfile = {
  subject: string;
  email: string;
  emailVerified: boolean;
  name: string;
  pictureUrl: string | null;
};

export type AuthState =
  | { status: "not_configured" }
  | { status: "signed_out" }
  | { status: "signed_in"; user: UserProfile };

