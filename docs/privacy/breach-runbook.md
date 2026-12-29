# Personal data breach runbook (GDPR Art. 33 and 34, US state laws)

A breach is any loss of confidentiality, integrity or availability of personal data: a leaked
database copy, a leaked key, a wrong access check that shows one player's data to another, a lost
backup key, or an email sent to the wrong person.

## Clock

- Hour 0: the time the operator becomes aware with reasonable certainty.
- Within 72 hours: notify the lead supervisory authority, unless the breach is unlikely to result
  in a risk to people (Art. 33). If some facts are not known yet, notify in phases.
- Without undue delay: notify the affected people when the risk is high (Art. 34).
- California residents: notify in the most expedient time (Cal. Civ. Code 1798.82) when
  unencrypted personal information or credentials were acquired. Notify the Attorney General when
  more than 500 California residents are affected. Check other US state laws for the affected
  residents.
- Processors must tell Cogore without undue delay (put this in each DPA).

## Steps

1. Contain (hour 0 to 4)
   - Stop the leak: revoke keys, turn off the route (feature flag), block the account or token.
   - Leaked secrets: follow `docs/runbooks/key-rotation.md`. Rotate `SESSION_PEPPER` (signs out
     everyone), `EMAIL_CODE_PEPPER`, `TOTP_ENC_KEY`, `DOC_TOKEN_KEY`, storage and provider keys.
   - Keep evidence: logs (14 days only, so copy them now), affected rows by id, timeline.
2. Assess (hour 4 to 24)
   - Which data kinds (use `data-inventory.md`), how many people, which countries.
   - Was the data encrypted or hashed? Session tokens, IPs and recovery codes are hashed; TOTP
     secrets and email addresses in `email_codes` are encrypted; backups are age-encrypted. A
     leak of only hashed or encrypted data with safe keys is usually low risk.
   - Risk to people: account takeover, exposure of email addresses, exposure of private messages.
3. Decide and notify (before hour 72)
   - Authority notice content (Art. 33(3)): nature of the breach, categories and approximate
     numbers of people and records, contact (`contact@cogore.com`), likely consequences, measures
     taken and proposed.
   - User notice content (Art. 34(2)), plain words, from `contact@cogore.com`: what happened, what
     data, what Cogore did, what the person can do (sign out other sessions, check second
     factors), contact.
   - For many people with no email (passkey-only accounts): a notice in Settings and on the site.
4. Record (always, even with no notice)
   - Art. 33(5) breach log in the operator's private records: facts, effects, actions, the
     decision to notify or not and why. Keep it for 5 years.
5. Review (within 2 weeks)
   - Root cause, the test that would have caught it, and a change to this runbook.

## Contacts

- Supervisory authority: the controller (Internet Technology Services LLC, US) has no EU
  establishment, so there is no lead authority. Notify the authority of each EU or EEA country
  where affected people live (through the EU representative, if one is named), and the UK ICO for
  UK residents.
- Processors: see `subprocessors.md`.
