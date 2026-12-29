import { useEffect, useState } from "react";
import { api } from "../../lib/api";

/** Sign-in methods that the API turns on. Email codes and passkeys are always on. */
export type SignInMethods = { github: boolean };

let request: Promise<SignInMethods> | undefined;

/**
 * Ask the API which optional sign-in methods are on. GitHub sign-in is on only
 * when the API has its OAuth values, so the site needs no new build for it.
 * One request per page. A failed request means "off", and the next call asks again.
 */
export function signInMethods(): Promise<SignInMethods> {
  request ??= api
    .GET("/v1/auth/methods")
    .then(({ data, response }) => {
      if (!response.ok || !data) throw new Error("The sign-in methods are not known.");
      return { github: data.github === true };
    })
    .catch(() => {
      request = undefined;
      return { github: false };
    });
  return request;
}

/** The sign-in methods, or `undefined` until the API answers. */
export function useSignInMethods(): SignInMethods | undefined {
  const [methods, setMethods] = useState<SignInMethods>();
  useEffect(() => {
    let live = true;
    void signInMethods().then((value) => {
      if (live) setMethods(value);
    });
    return () => {
      live = false;
    };
  }, []);
  return methods;
}
