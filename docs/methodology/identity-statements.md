# Tagline, mission, vision and values

Method for the four identity texts of a brand kit. Reviewed: 2026-12-14. Re-check: 2027-12-14.

## The four terms

| Term | Question it answers | Reader and place | Form | How often it changes |
| --- | --- | --- | --- | --- |
| Tagline | What do I gain? | a stranger, in three seconds: under the logo, README first line, social card | at most 8 words, one promise | every few years, with the positioning |
| Mission | What do we do, for whom, now? | users deciding to adopt, contributors | one sentence: verb, who, what, the difference | as long as the product's job holds |
| Vision | What is true in the world when the mission works? | the team, choosing what to build next | one sentence: a state of the world 5 to 10 years out | rarely |
| Values | How do we decide when two good options conflict? | the team and its agents, in every review | 3 to 5 items (aim for 3 or 4): a word, one line, one "So we ..." behaviour | the most stable of the four |

Write them in this order: mission, vision, values, tagline. The mission is the present purpose, the vision is the
future built from it, the values are the rules for how to get there, and the tagline is drawn from the mission but
written for a customer.

A tagline is not the descriptor. The descriptor says what the thing is ("Invoice tool for small teams"); the tagline
says what the reader gains. A tagline that repeats the descriptor wastes the line.

Write each language on its own. Do not translate a tagline word for word.

## A test for a good one

| Term | It passes when | It fails when |
| --- | --- | --- |
| Tagline | a stranger can say what they gain after one reading; it sounds right said aloud | it names the category, lists features or could belong to any competitor |
| Mission | it names who it serves and what would be missing without the product | it is a wish ("to be the best"), or two sentences joined by "and" |
| Vision | you can imagine checking whether the world is like that | it is a task with a deadline, or restates the mission |
| Values | each one has made you refuse something that was otherwise a good idea | nobody would defend the opposite ("we value quality") |

## Worked example

Example Co is a made-up company with a tool that sends invoices.

| Text | Weak | Better | Why |
| --- | --- | --- | --- |
| Tagline | Modern invoicing software. | Send it once. Get paid. | the gain, not the category |
| Mission | We strive for excellence in finance. | Gives small teams invoices that are correct the first time, without an accountant. | verb, who, what, difference |
| Vision | Ship version 2 next year. | No small team waits for money because of a wrong invoice. | a state of the world |
| Value | Quality. | Clarity: every amount can be traced. So we show the calculation next to each total. | decides between options |

In `brand.yaml` (schema 1 keys at the top level; [schema 2](../configuration.md#schema-2-pre-release) puts them under
`identity`):

```yaml
tagline: {en: Send it once. Get paid.}
mission: {en: "Gives small teams invoices that are correct the first time, without an accountant."}
vision: {en: No small team waits for money because of a wrong invoice.}
values:
  - word: {en: Clarity}
    line: {en: Every amount can be traced.}
    behaviour: {en: So we show the calculation next to each total.}
  - word: {en: Care}
    line: {en: The reader's time comes first.}
    behaviour: {en: So we ask for nothing the invoice does not need.}
  - word: {en: Evidence}
    line: {en: Measure before claiming.}
    behaviour: {en: So we publish how we counted.}
```

## What is checked

| Rule | Checked by |
| --- | --- |
| tagline, mission and vision are present, in every language of the kit | `brandforge check` |
| values, when given, are 3 to 5, each with word, line and behaviour in every language | `brandforge check` |
| word count, one sentence, tagline differs from the descriptor | `brandforge check` warns, `--strict` fails |
| the vision is worth wanting, a value is really followed | advice only: no check can say this |

## How to review them

Once when the kit gets its first version, then once a year, and whenever the product's job changes.

1. Read the four texts aloud, in each language, and run the table of tests above.
2. For each value, find one decision of the past year that it settled. A value that settled none is a candidate to drop.
3. For the vision, name what is now closer to true and what is not.
4. Change a text only in `brand.yaml`, then run `brandforge build`. Record the review date in the commit message.

**Is the method followed?** Count, once a year, how many kits had their identity texts reviewed in the last 12 months,
and how many values were cited by a decision.

## Sources

The split between the four terms is common to management texts and brand guides, which disagree on details; there is
no standard. The limits (8 words, one sentence, 3 to 5 values) are our working rules, not research results. Read on
2026-12-14, mostly as search summaries:

- [IONOS: company mission, vision and values](https://www.ionos.com/digitalguide/startup/get-started/company-mission-vision-values.md)
- [Shopify: mission vs. vision](https://www.shopify.com/blog/difference-between-mission-and-vision)
- [Envato Tuts+: how to write a great tagline](https://business.tutsplus.com/tutorials/how-to-write-a-great-tagline-for-your-business-workable-examples--cms-26498)
- [Column Five: the secrets behind a great tagline](https://www.columnfivemedia.com/the-secrets-behind-a-great-tagline)
