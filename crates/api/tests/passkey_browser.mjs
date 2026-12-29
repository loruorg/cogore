// Real WebAuthn browser tests against the local API, Postgres, and Redis.
// Start the local API and site before this command. No requests are intercepted.
import assert from 'node:assert/strict';
import { chromium } from '@playwright/test';
const site = process.env.TEST_SITE_URL ?? 'http://localhost:4342';
const api = process.env.TEST_API_URL ?? 'http://localhost:8081';
const browser = await chromium.launch();
try {
  const context = await browser.newContext();
  const page = await context.newPage();
  await page.goto(site);
  const cdp = await context.newCDPSession(page);
  await cdp.send('WebAuthn.enable');
  const { authenticatorId } = await cdp.send('WebAuthn.addVirtualAuthenticator', { options: {
    protocol: 'ctap2', ctap2Version: 'ctap2_1', transport: 'internal', hasResidentKey: true,
    hasUserVerification: true, isUserVerified: true, automaticPresenceSimulation: true,
  }});
  const request = async (path, method='POST', body) => page.evaluate(async ({api,path,method,body}) => {
    const response = await fetch(api+path, {method, credentials:'include', headers: method==='GET'?{}:{'Content-Type':'application/json','X-Cogore-CSRF':'1'}, ...(body===undefined?{}:{body:JSON.stringify(body)})});
    return {status:response.status, body:response.status===204?null:await response.json()};
  }, {api,path,method,body});
  const expect = async (path,method,body,status=200) => {const result=await request(path,method,body);assert.equal(result.status,status,JSON.stringify(result));return result.body;};
  const create = async (challenge) => page.evaluate(async (options) => {
    const key=PublicKeyCredential.parseCreationOptionsFromJSON(options);
    return (await navigator.credentials.create({publicKey:key})).toJSON();
  },challenge.publicKey);
  const get = async (challenge) => page.evaluate(async (options) => {
    const key=PublicKeyCredential.parseRequestOptionsFromJSON(options);
    return (await navigator.credentials.get({publicKey:key})).toJSON();
  },challenge.publicKey);
  const finish = (challenge,credential) => ({challengeId:challenge.challengeId,credential});
  const tamperOrigin = (credential) => {
    const changed=structuredClone(credential);
    const data=JSON.parse(Buffer.from(changed.response.clientDataJSON,'base64url'));
    data.origin='https://attacker.invalid';
    changed.response.clientDataJSON=Buffer.from(JSON.stringify(data)).toString('base64url');
    return changed;
  };
  const signup=await expect('/v1/auth/passkey/register/start','POST',{locale:'en',turnstile:'local-browser-test-proof',ageConfirmed:true});
  assert.deepEqual(signup.publicKey.pubKeyCredParams.map(v=>v.alg).sort((a,b)=>a-b),[-35,-8,-7]);
  assert.equal(signup.publicKey.authenticatorSelection.userVerification,'required');
  assert.equal(signup.publicKey.authenticatorSelection.residentKey,'required');
  const registered=await create(signup);
  await expect('/v1/auth/passkey/register/finish','POST',finish(signup,tamperOrigin(registered)),400);
  const account=await expect('/v1/auth/passkey/register/finish','POST',finish(signup,registered));
  assert.equal(account.needs2fa,false); assert.equal(account.user.email,null);assert.equal(account.user.hasPasskeys,true);
  await expect('/v1/auth/passkey/register/finish','POST',finish(signup,registered),400);
  const firstKeys=await expect('/v1/me/passkeys','GET');assert.equal(firstKeys.items.length,1);
  const originalCookie=(await context.cookies(api)).find(c=>c.name==='cg_session');assert.ok(originalCookie?.httpOnly);assert.equal(originalCookie.sameSite,'Lax');
  await expect('/v1/auth/logout','POST',undefined,204);
  await expect('/v1/me','GET',undefined,401);
  const login=await expect('/v1/auth/passkey/login/start','POST');
  const assertion=await get(login);
  await expect('/v1/auth/passkey/login/finish','POST',finish(login,tamperOrigin(assertion)),400);
  const signed=await expect('/v1/auth/passkey/login/finish','POST',finish(login,assertion));assert.equal(signed.user.id,account.user.id);
  await expect('/v1/auth/passkey/login/finish','POST',finish(login,assertion),400);
  const keys=await expect('/v1/me/passkeys','GET');assert.ok(keys.items[0].lastUsedAt);
  await expect(`/v1/me/passkeys/${keys.items[0].id}`,'DELETE',undefined,403);
  const fresh=await expect('/v1/me/step-up/passkey/start','POST');
  await expect('/v1/me/step-up/passkey/finish','POST',finish(fresh,await get(fresh)));
  await expect(`/v1/me/passkeys/${keys.items[0].id}`,'DELETE',undefined,400);
  const second=await expect('/v1/me/passkeys/register/start','POST',{name:'Second device'});
  // A second virtual device permits another credential for the same user.
  await cdp.send('WebAuthn.removeVirtualAuthenticator',{authenticatorId});
  const replacement=await cdp.send('WebAuthn.addVirtualAuthenticator',{options:{protocol:'ctap2',transport:'internal',hasResidentKey:true,hasUserVerification:true,isUserVerified:true,automaticPresenceSimulation:true}});
  const added=await expect('/v1/me/passkeys/register/finish','POST',finish(second,await create(second)));
  assert.equal(added.name,'Second device');
  const step=await expect('/v1/me/step-up/passkey/start','POST');
  await expect('/v1/me/step-up','POST',{method:'passkey',...finish(step,await get(step))});
  await expect(`/v1/me/passkeys/${firstKeys.items[0].id}`,'DELETE',undefined,204);
  assert.equal((await expect('/v1/me/passkeys','GET')).items.length,1);
  const missingUv=await expect('/v1/auth/passkey/login/start','POST');
  await cdp.send('WebAuthn.setUserVerified',{authenticatorId:replacement.authenticatorId,isUserVerified:false});
  // A browser cannot satisfy required verification on this device.
  await page.evaluate(async (options) => {
    const key=PublicKeyCredential.parseRequestOptionsFromJSON(options);key.timeout=1000;
    try {await navigator.credentials.get({publicKey:key,signal:AbortSignal.timeout(1500)});throw Error('Unverified credential accepted');}
    catch(error){if(!['NotAllowedError','TimeoutError'].includes(error.name))throw error;}
  },missingUv.publicKey);
  console.log('Passkey browser checks passed: resident signup, allowed algorithms, origin checks, replay, login, step-up, last-method guard, key rotation, and required verification.');
} finally { await browser.close(); }
