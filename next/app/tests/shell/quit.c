/* Asks a window to close, as the cross in its frame does: quit WINDOW-ID.
 * xdotool of this container cannot. */
#include <X11/Xlib.h>
#include <stdlib.h>

int main(int count, char **words) {
    Display *screen = XOpenDisplay(NULL);
    if (count != 2 || !screen) return 1;
    XEvent event = {0};
    event.xclient.type = ClientMessage;
    event.xclient.window = strtoul(words[1], NULL, 0);
    event.xclient.message_type = XInternAtom(screen, "WM_PROTOCOLS", False);
    event.xclient.format = 32;
    event.xclient.data.l[0] = (long)XInternAtom(screen, "WM_DELETE_WINDOW", False);
    event.xclient.data.l[1] = CurrentTime;
    XSendEvent(screen, event.xclient.window, False, NoEventMask, &event);
    XCloseDisplay(screen);
    return 0;
}
