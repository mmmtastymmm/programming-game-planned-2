# The fixture's player purifier (Q69): it passes water north, from the
# pipe behind it, which the tank fills, to the pipe in front, which the
# second printer stands on, and keeps the dirt.
while True:
    if me().pouring != "n":
        pour("n")
        log("passing", me().pouring)
    log("purifier holds", me().store["waste"], "water", me().water)
    wait(5)
