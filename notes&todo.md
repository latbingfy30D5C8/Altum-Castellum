# cool to-do:
meh
# technical to-do
- i know it's a synchronous and single thread as possible project, but make the logging in a different thread(or something like that) for fucks sake, please.
- logit() should add time
- some kind of custom buffer, that holds the String and the offset with a drain limit. For the connections field in the ACServer.
- compact bufreader
# notes:
- multiple instances of ACClient may be found in the network, a name field for the server struct can considered later