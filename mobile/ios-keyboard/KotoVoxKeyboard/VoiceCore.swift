import Foundation

struct VoiceCoreErrorPayload: Decodable {
    let code: String
    let message: String
}

struct VoiceCoreEnvelope<T: Decodable>: Decodable {
    let ok: Bool
    let data: T?
    let error: VoiceCoreErrorPayload?
}

enum VoiceCoreFailure: LocalizedError {
    case ffi(String)
    case core(code: String, message: String)
    case decoding(String)

    var errorDescription: String? {
        switch self {
        case .ffi(let message): return message
        case .core(_, let message): return message
        case .decoding(let message): return "Invalid voice-core response: \(message)"
        }
    }
}

private struct DictationText: Decodable {
    let text: String
}

private struct ConfiguredPayload: Decodable {
    let configured: Bool
}

/// Thin Swift wrapper around ext/voice-core/voice_core.h (C ABI JSON envelopes).
final class VoiceCoreClient {
    static let shared = VoiceCoreClient()

    private init() {}

    private func decode<T: Decodable>(_ type: T.Type, from pointer: UnsafeMutablePointer<CChar>?) throws -> T {
        guard let pointer else {
            throw VoiceCoreFailure.ffi("voice-core returned a null response")
        }
        defer { voice_core_string_free(pointer) }
        let json = String(cString: pointer)
        let data = Data(json.utf8)
        let envelope: VoiceCoreEnvelope<T>
        do {
            envelope = try JSONDecoder().decode(VoiceCoreEnvelope<T>.self, from: data)
        } catch {
            throw VoiceCoreFailure.decoding(error.localizedDescription)
        }
        guard envelope.ok, let payload = envelope.data else {
            let code = envelope.error?.code ?? "CORE_ERROR"
            let message = envelope.error?.message ?? "voice-core request failed"
            throw VoiceCoreFailure.core(code: code, message: message)
        }
        return payload
    }

    /// Points voice-core at the App Group container (models and entitlement state only).
    func configure(appGroup: String) throws {
        let fileManager = FileManager.default
        guard let container = fileManager.containerURL(
            forSecurityApplicationGroupIdentifier: appGroup
        ) else {
            throw VoiceCoreFailure.ffi("App Group \(appGroup) is not configured in entitlements")
        }
        let dataDir = container.appendingPathComponent("KotoVoxData", isDirectory: true)
        try fileManager.createDirectory(at: dataDir, withIntermediateDirectories: true)
        let result: ConfiguredPayload = try dataDir.path.withCString { cPath in
            try decode(ConfiguredPayload.self, from: voice_core_set_data_dir(cPath))
        }
        if !result.configured {
            throw VoiceCoreFailure.ffi("voice-core rejected the App Group data directory")
        }
    }

    /// Transcribes in-memory 16 kHz mono float PCM; audio never touches disk.
    func transcribe(samples: [Float]) throws -> String {
        let pointer: UnsafeMutablePointer<CChar>? = samples.withUnsafeBufferPointer { buffer in
            voice_core_transcribe_pcm(buffer.baseAddress, buffer.count)
        }
        let result: DictationText = try decode(DictationText.self, from: pointer)
        return result.text
    }
}
