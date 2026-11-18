# User Interviews: Leash for Solana

Goal: learn whether Solana agent builders have real money at risk and what they would use. Talk to five before writing the program. At least two should not be friends.

## Rules

- Ask before you pitch. Show Leash only at the end.
- Stories beat opinions. "Last week my bot..." counts. "I'd probably want..." is weak.
- Write down their words, not yours.
- Ask for a decision, not praise: "Will you run your agent behind it on devnet next month, yes or no?"

## Questions (about 15 minutes)

**What they do today**
1. What is your agent doing, and what does it pay for?
2. Where does its money sit? Who holds the key?
3. How much is in there at any time? What is the most it could lose in one bad hour?

**Fear and history**
4. Has an agent of yours ever done something with money you did not want? What happened?
5. What stops it from draining the wallet today? A system, or hope?
6. What one action would make you shut it down for good?

**What they would want**
7. If you could set rules on the wallet, which three first?
8. When the agent is blocked, what should happen: retry, ask you, stop?
9. How do you want to hear about it: Telegram, Discord, email, dashboard?
10. SOL, USDC, or both? Do you pay wallets, programs, or both?
11. Who else would have to agree before you put real money behind it? Would you need an audit?

**Money and close**
12. Have you paid for any tool that protects this? How much, and why that one?
13. If this existed next month, would you try it on devnet? Yes or no.
14. Can I show you a working version in a few weeks?

## Notes template (one per interview)

```
Date:
Name / handle:
Friend? yes / no
What the agent does:
Where funds sit, how much:
Worst incident (their words):
Current protection:
Top 3 rules wanted:
Alert channel:
SOL / USDC / both; wallets / programs:
Audit needed before real money? 
Paid for anything similar? what, how much:
Would try on devnet next month? yes / no / maybe
Quote worth keeping:
Follow-up promised:
```

## Decision rule after five interviews

| Result | Decision |
|---|---|
| 3 or more have real funds at risk and say "yes" to devnet | Build version 1 as planned |
| Funds at risk, but they want different rules | Rewrite FRD.md around their rules, then build |
| Few have funds at risk | Do not build; look for the group that does |
| Everyone says "maybe" | Treat as no; ask what would make it a yes |
