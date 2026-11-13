/* SPDX-License-Identifier: GPL-2.0 */
/*
 * Out-of-tree TPROXY/socket modules for a kernel built without
 * CONFIG_NF_TPROXY_* / CONFIG_NF_SOCKET_*: udp{4,6}_lib_lookup are only
 * exported when those options are set, but __udp{4,6}_lib_lookup always are.
 * These are verbatim copies of the v6.6 wrappers (net/ipv{4,6}/udp.c).
 */
#ifndef NF_UDP_LOOKUP_COMPAT_H
#define NF_UDP_LOOKUP_COMPAT_H
#include <net/udp.h>
#if IS_ENABLED(CONFIG_IPV6)
#include <net/ipv6.h>
#include <net/ip6_route.h>
#endif

static inline struct sock *nf_compat_udp4_lib_lookup(struct net *net, __be32 saddr, __be16 sport,
		__be32 daddr, __be16 dport, int dif)
{
	struct sock *sk = __udp4_lib_lookup(net, saddr, sport, daddr, dport,
					    dif, 0, net->ipv4.udp_table, NULL);
	if (sk && !refcount_inc_not_zero(&sk->sk_refcnt))
		sk = NULL;
	return sk;
}
#define udp4_lib_lookup nf_compat_udp4_lib_lookup

#if IS_ENABLED(CONFIG_IPV6)
static inline struct sock *nf_compat_udp6_lib_lookup(struct net *net, const struct in6_addr *saddr,
		__be16 sport, const struct in6_addr *daddr, __be16 dport, int dif)
{
	struct sock *sk = __udp6_lib_lookup(net, saddr, sport, daddr, dport,
					    dif, 0, net->ipv4.udp_table, NULL);
	if (sk && !refcount_inc_not_zero(&sk->sk_refcnt))
		sk = NULL;
	return sk;
}
#define udp6_lib_lookup nf_compat_udp6_lib_lookup
#endif
#endif
