using System.Runtime.InteropServices;
using System.Security.Cryptography;

namespace DeliberatelyGeneric;

/// <summary>Secure random bytes that stay different in processes restored from one memory snapshot.</summary>
internal static class SystemRandom
{
    /// <summary>
    /// On Linux, .NET takes its random bytes from OpenSSL, which keeps its state in memory, so every restored copy
    /// gets the same ones. The kernel's bytes differ in each. Combining the two is never weaker than either.
    /// </summary>
    internal static void Fill(Span<byte> bytes)
    {
        RandomNumberGenerator.Fill(bytes);
        MixInKernelBytes(bytes);
    }

    internal static void MixInKernelBytes(Span<byte> bytes)
    {
        if (!OperatingSystem.IsLinux()) return;
        Span<byte> kernel = stackalloc byte[bytes.Length]; // always small: 32 bytes at most
        nint read = GetRandom(ref MemoryMarshal.GetReference(kernel), (nuint)kernel.Length, 0);
        // Negative where a sandbox blocks the call. The bytes from .NET are still secure.
        for (int i = 0; i < read; i++) bytes[i] ^= kernel[i];
    }

    // Not /dev/urandom: .NET locks every file it opens, and CRIU won't snapshot a process that holds a lock.
    [DllImport("libc", EntryPoint = "getrandom")]
    private static extern nint GetRandom(ref byte buffer, nuint length, uint flags);
}
