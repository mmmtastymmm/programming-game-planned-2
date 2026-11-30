# A starter incinerator: it burns the waste bots bring it, a little every
# tick, and makes power for its grid only while it burns (docs/10), all by
# itself, so this program only waits. While it burns it makes smog as well
# (docs/11), which hurts a bot that stands in it: the starter bots feed it
# only when no landfill or composter has room (CHOICES, in lib/jobs.py).

while True:
    wait(60)
