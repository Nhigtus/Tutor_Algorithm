# Fibonacci sin memoria: calcula lo mismo una y otra vez.

def fib(n):
    if n < 2:
        return n
    return fib(n - 1) + fib(n - 2)


print("fib(6) =", fib(6))
