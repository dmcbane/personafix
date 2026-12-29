# A late request that came too early for the test

**Symptom.** `hub::never_forgotten::what_comes_late_changes_nothing` failed in CI, once, with
`hub_shared_changed`: "your group can read this copy". It passed on the computer it was written on.

**Root cause.** The test kept a request to share back for about 0.3 s and took for granted that the app
sends the character twice within that time. On a slow computer the request arrives between the two. The
first of them was refused, and a refused request leaves no revision on the server, so the late one counts
as the newest. The app then rightly sends nothing and says that the group can read the copy. Nothing got
out, and the app needed no change.

**Fix.** `Fault::Later` keeps the request until the test calls `Between::arrive`, which also makes sure that
the server has answered. The order that CI ran into is now a case of its own.

**Follow-up.** `Fault::Late` still goes by the clock. It is only for `many_steps`, where any order has to be
right. Don't use it where a test depends on the order.
