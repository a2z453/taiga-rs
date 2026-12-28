import { env } from "cloudflare:workers";
import { headers } from "next/headers";

// Enable only behind a gateway that strips spoofed identity headers.
export async function getUser() {
  if (!env.AUTH_USER_HEADER) return null;
  const userId = (await headers()).get(env.AUTH_USER_HEADER)?.trim();
  return userId ? { userId } : null;
}

export function signInPath(returnTo: string) {
  return "/signin?return_to=" + encodeURIComponent(returnTo);
}

export function signOutPath(returnTo: string) {
  return "/signout?return_to=" + encodeURIComponent(returnTo);
}
