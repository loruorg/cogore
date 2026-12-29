import { ApiError, type ApiTypes, api, mutation, result } from "../../lib/api";

export async function createPasskey(challenge: ApiTypes["PasskeyChallenge"]) {
  if (
    typeof PublicKeyCredential === "undefined" ||
    !PublicKeyCredential.parseCreationOptionsFromJSON
  )
    throw new ApiError(
      0,
      "This browser cannot use passkeys. Use an email code.",
      "error.passkeyUnsupported",
    );
  const publicKey = PublicKeyCredential.parseCreationOptionsFromJSON(
    challenge.publicKey as PublicKeyCredentialCreationOptionsJSON,
  );
  const credential = (await navigator.credentials.create({
    publicKey,
  })) as PublicKeyCredential | null;
  if (!credential) throw new ApiError(0, "No passkey was created.", "error.passkeyNotCreated");
  return { challengeId: challenge.challengeId, credential: credential.toJSON() };
}
export async function getPasskey(challenge: ApiTypes["PasskeyChallenge"]) {
  if (
    typeof PublicKeyCredential === "undefined" ||
    !PublicKeyCredential.parseRequestOptionsFromJSON
  )
    throw new ApiError(
      0,
      "This browser cannot use passkeys. Use an email code.",
      "error.passkeyUnsupported",
    );
  const publicKey = PublicKeyCredential.parseRequestOptionsFromJSON(
    challenge.publicKey as PublicKeyCredentialRequestOptionsJSON,
  );
  const credential = (await navigator.credentials.get({ publicKey })) as PublicKeyCredential | null;
  if (!credential) throw new ApiError(0, "No passkey was selected.", "error.passkeyNotSelected");
  return { challengeId: challenge.challengeId, credential: credential.toJSON() };
}
export async function passkeyLogin() {
  const challenge = result(await api.POST("/v1/auth/passkey/login/start", mutation));
  return result(
    await api.POST("/v1/auth/passkey/login/finish", {
      ...mutation,
      body: await getPasskey(challenge),
    }),
  );
}
