# Trusted proxy client addresses

`TRUSTED_PROXY_CIDRS` is empty by default. In that state the API uses the TCP peer address for limits and audit hashes. Never use `0.0.0.0/0` or `::/0` as a shortcut. Set only the exact proxy networks that can reach this API. The network firewall must also restrict direct API access.

The middleware and auth handlers use one `client_ip` helper. A trusted immediate peer can provide `CF-Connecting-IP`. If it is absent, the helper reads `X-Forwarded-For` from right to left and selects the first untrusted address. A direct untrusted peer cannot select a client address through either header. Two `CF-Connecting-IP` headers always give400. Malformed trusted values, repeated forwarded lists, more than32 addresses, or a forwarded list above4096bytes give400.

Before deployment, configure the edge rate rule for `/v1/auth/*`. The rule must count by the edge client IP, not by the proxy IP. Retain the application email send and token-attempt limits. Confirm the real proxy CIDRs from the deployed network and strip client-supplied forwarded headers at the outer proxy. This repository has no Cloudflare account credentials and has not deployed that rule.

Evidence: the real HTTP test `b2_proxy_ip_limits_use_only_explicit_trusted_peers` sends11 different trusted IP values and gets11 accepted email starts. The eleventh request from one trusted value gets429. With an empty trust list, all requests share the TCP peer bucket. Duplicate Cloudflare headers give400. Unit checks cover IPv6 and a multi-proxy chain.
