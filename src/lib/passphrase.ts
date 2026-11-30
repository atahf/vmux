export const SHORTEST_PASSPHRASE = 8;

export type PassphrasePurpose = "export" | "import";

export type PassphraseCheck = { ready: true } | { ready: false; problem: string | null };

export function checkPassphrase(
  purpose: PassphrasePurpose,
  passphrase: string,
  repeated: string,
): PassphraseCheck {
  if (purpose === "import") return passphrase ? { ready: true } : { ready: false, problem: null };
  if (Array.from(passphrase).length < SHORTEST_PASSPHRASE) {
    return { ready: false, problem: `At least ${SHORTEST_PASSPHRASE} characters.` };
  }
  if (passphrase !== repeated) return { ready: false, problem: "The passphrases don't match." };
  return { ready: true };
}
