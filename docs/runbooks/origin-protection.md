# Origin protection

Goal: only Cloudflare can reach the origin. The API trusts `CF-Connecting-IP`
from Traefik (`TRUSTED_PROXY_CIDRS`), so a direct visitor must not reach Traefik. This
page lists the options.

Applied in production: the `api` service labels in `infra/compose/docker-compose.dokploy.yml`
make the Traefik route for `api.cogore.com` with an IP allow list of the Cloudflare ranges.
A direct visitor to the host gets 403 from Traefik for this host name. The host firewall
and the Traefik static configuration are shared with other apps on nc1 and do not change.
Refresh the ranges in the labels when Cloudflare changes them.

## Option A: Cloudflare Tunnel (preferred)

No public port on the host.

1. In Cloudflare Zero Trust, make a tunnel `cogore-prod`. Keep the token secret.
2. Run `cloudflared` on the host (a service in Dokploy, or a system service) with the
   tunnel token. Route `api.cogore.com` to `https://localhost:443` (Traefik) with "No TLS
   verify" off and the origin server name `api.cogore.com`, or to `http://localhost:80`.
3. Close ports 80 and 443 in the host firewall. Keep SSH only for the Tailscale network.
4. Traefik: trust forwarded headers only from `cloudflared` (`127.0.0.1/32`).

## Option B: firewall with the Cloudflare ranges

1. Allow ports 80 and 443 only from the Cloudflare ranges
   (`https://www.cloudflare.com/ips-v4` and `ips-v6`). Docker publishes ports past `ufw`,
   so put the rules in the `DOCKER-USER` chain (iptables) or in the provider firewall.
2. Refresh the ranges every month. A stale list blocks new Cloudflare addresses.
3. Use "Full (strict)" TLS in Cloudflare with an origin certificate on Traefik.
4. Optional: authenticated origin pulls (mTLS) on Traefik.

## Traefik

In the Dokploy Traefik static configuration, trust the forwarded headers only from the
proxy in front:

```yaml
entryPoints:
  websecure:
    address: ':443'
    forwardedHeaders:
      trustedIPs:
        # Option A: 127.0.0.1/32. Option B: every Cloudflare range, IPv4 and IPv6.
        - 173.245.48.0/20
        # ...the full list
```

Traefik passes `CF-Connecting-IP` through unchanged. The API reads it only when the TCP
peer is Traefik (`TRUSTED_PROXY_CIDRS` = the `dokploy-network` subnet).

## Cloudflare rules (zone `cogore.com`)

- DNS: `cogore.com` (Worker custom domain), `api.cogore.com` and `staging-api.cogore.com`
  proxied (orange cloud). No record shows the origin address.
- SSL/TLS: Full (strict). Always use HTTPS. Minimum TLS 1.2. Traefik serves a Cloudflare
  Origin CA certificate for `api.cogore.com` only (Dokploy, Certificates, "Cogore API
  origin", ends 2041-12-23). Without it, strict TLS gives error 526 for the API. If the
  certificate must go, set the zone to "full" first.
- WAF managed rules: on.
- Rate limit rule `auth`: path starts with `/v1/auth/`, host `api.cogore.com`, count by
  IP, 30 requests in 10 minutes, action block for 10 minutes. The API
  keeps its own limits; the edge rule stops floods before the origin.
- Cache rule: `api.cogore.com/v1/levels/*/histograms` cache 10 minutes. No other API
  cache.

## Check

1. From a host outside Cloudflare: `curl -m 5 https://<origin-ip>/healthz -k` must time
   out or be refused.
2. `curl -H 'CF-Connecting-IP: 203.0.113.1' https://api.cogore.com/healthz` works, and
   the API logs show the real client hash, not `203.0.113.1`, because Cloudflare
   overwrites the header.
3. Send 31 sign-in starts in 10 minutes from one address: the edge rule blocks the 31st.
