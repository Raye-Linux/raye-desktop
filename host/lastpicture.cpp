// SPDX-License-Identifier: GPL-3.0-or-later

#include "lastpicture.h"

#include <QFile>
#include <QTimer>

#include <array>
#include <atomic>
#include <climits>
#include <csignal>
#include <chrono>
#include <cstring>
#include <fcntl.h>
#include <sys/prctl.h>
#include <unistd.h>

namespace
{
int s_display = -1;
std::array<char, PATH_MAX> s_file{};
std::atomic<pid_t> s_holder{0};
std::atomic<pid_t> s_crashed{0};
alignas(16) std::array<char, 64 * 1024> s_stack;

// Everything from here to install() runs in a process that has just crashed:
// only calls that are safe in a signal handler.

void keepPicture()
{
    // the other connections close, D-Bus first: the next shell needs the names
    if (s_display > 0)
        close_range(0, s_display - 1, 0);
    close_range(s_display + 1, ~0U, 0);
    prctl(PR_SET_NAME, LastPicture::processName);
    sigset_t none;
    sigemptyset(&none);
    sigprocmask(SIG_SETMASK, &none, nullptr);
    signal(SIGALRM, SIG_DFL);
    signal(SIGTERM, SIG_DFL);
    alarm(LastPicture::longest);
    for (;;)
        pause();
}

void writeHolder(pid_t pid)
{
    std::array<char, 16> digits;
    size_t at = digits.size();
    for (; pid > 0 && at > 0; pid /= 10)
        digits[--at] = char('0' + pid % 10);
    const int fd = open(s_file.data(), O_WRONLY | O_CREAT | O_TRUNC | O_CLOEXEC | O_NOFOLLOW, 0600);
    if (fd < 0)
        return;
    [[maybe_unused]] const ssize_t written = write(fd, digits.data() + at, digits.size() - at);
    close(fd);
}

void crashed(int number, siginfo_t *info, void *)
{
    pid_t nobody = 0;
    if (!s_crashed.compare_exchange_strong(nobody, gettid())) {
        if (nobody != gettid())
            for (;;) // another thread is at it, and ends us all
                pause();
        signal(number, SIG_DFL); // a crash in here: the plain way
        raise(number);
        return;
    }

    if (s_display >= 0 && s_holder == 0) {
        const pid_t holder = _Fork();
        if (holder == 0)
            keepPicture();
        if (holder > 0)
            writeHolder(holder);
    }

    const pid_t copy = _Fork();
    if (copy > 0)
        _exit(128 + number);
    if (copy == 0)
        close_range(3, ~0U, 0);
    // The copy (or this process, when there is none) goes back to the place of
    // the crash and dies there, for a crash file that shows it.
    signal(number, SIG_DFL);
    if (info->si_code <= 0) // sent, or abort(): the place alone does not crash
        raise(number);
}

// the process that keeps a picture, 0 when there is none
pid_t holderIn(const char *file)
{
    QFile number(QString::fromLocal8Bit(file));
    if (!number.open(QIODevice::ReadOnly))
        return 0;
    const int pid = number.read(16).trimmed().toInt();
    if (pid <= 1)
        return 0;
    QFile name(QStringLiteral("/proc/%1/comm").arg(pid));
    return name.open(QIODevice::ReadOnly) && name.readAll().trimmed() == LastPicture::processName ? pid : 0;
}
}

LastPicture::LastPicture(QObject *parent)
    : QObject(parent)
    , m_held(s_holder != 0)
{
}

void LastPicture::install(int display, const char *file)
{
    if (strlen(file) >= s_file.size())
        return;
    strcpy(s_file.data(), file);
    s_display = display;
    s_holder = holderIn(file);

    // its own stack: a crash can be the end of the usual one
    stack_t stack{};
    stack.ss_sp = s_stack.data();
    stack.ss_size = s_stack.size();
    sigaltstack(&stack, nullptr);
    struct sigaction action{};
    action.sa_sigaction = crashed;
    action.sa_flags = SA_SIGINFO | SA_ONSTACK | SA_NODEFER;
    sigemptyset(&action.sa_mask);
    for (const int number : {SIGSEGV, SIGBUS, SIGABRT, SIGFPE, SIGILL})
        sigaction(number, &action, nullptr);
}

bool LastPicture::held() const
{
    return m_held;
}

void LastPicture::release()
{
    if (s_holder == 0)
        return;
    s_holder = 0;
    // asked again: it may have ended by itself, and its number be another's
    if (const pid_t pid = holderIn(s_file.data()))
        kill(pid, SIGKILL);
    unlink(s_file.data());
    // Our taskbar asks for its room after that: with two of them there for a
    // moment, the compositor can leave maximised windows one taskbar too short.
    QTimer::singleShot(std::chrono::milliseconds(400), this, [this] {
        m_held = false;
        Q_EMIT heldChanged();
    });
}
