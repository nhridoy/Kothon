import AVFoundation
import UIKit

final class KeyboardViewController: UIInputViewController {
    private let targetSampleRate = 16_000.0
    private let targetFormat = AVAudioFormat(
        commonFormat: .pcmFormatFloat32,
        sampleRate: 16_000,
        channels: 1,
        interleaved: false
    )!

    private let audioEngine = AVAudioEngine()
    private var converter: AVAudioConverter?
    private let sampleLock = NSLock()
    private var samples: [Float] = []
    private var isRecording = false
    private var isTranscribing = false

    private let statusLabel = UILabel()
    private let toggleButton = UIButton(type: .system)
    private let nextKeyboardButton = UIButton(type: .system)

    override func viewDidLoad() {
        super.viewDidLoad()
        configureUI()
        configureVoiceCore()
    }

    private func configureUI() {
        view.backgroundColor = UIColor(red: 0.07, green: 0.07, blue: 0.08, alpha: 1.0)

        statusLabel.text = "KotoVox offline dictation"
        statusLabel.textColor = UIColor(white: 0.68, alpha: 1.0)
        statusLabel.font = .systemFont(ofSize: 13)
        statusLabel.accessibilityIdentifier = "kotovox-status"

        toggleButton.setTitle("Dictate", for: .normal)
        toggleButton.setTitleColor(.white, for: .normal)
        toggleButton.backgroundColor = UIColor(red: 0.15, green: 0.39, blue: 0.92, alpha: 1.0)
        toggleButton.layer.cornerRadius = 8
        toggleButton.accessibilityLabel = "Start or stop KotoVox dictation"
        toggleButton.addTarget(self, action: #selector(toggleDictation), for: .touchUpInside)

        nextKeyboardButton.setTitle("Next Keyboard", for: .normal)
        nextKeyboardButton.setTitleColor(UIColor(white: 0.68, alpha: 1.0), for: .normal)
        nextKeyboardButton.titleLabel?.font = .systemFont(ofSize: 12)
        nextKeyboardButton.addTarget(self, action: #selector(advanceToNextInputMode), for: .touchUpInside)

        let stack = UIStackView(arrangedSubviews: [statusLabel, toggleButton, nextKeyboardButton])
        stack.axis = .horizontal
        stack.spacing = 12
        stack.alignment = .center
        stack.translatesAutoresizingMaskIntoConstraints = false
        view.addSubview(stack)

        NSLayoutConstraint.activate([
            stack.leadingAnchor.constraint(equalTo: view.leadingAnchor, constant: 16),
            stack.trailingAnchor.constraint(equalTo: view.trailingAnchor, constant: -16),
            stack.topAnchor.constraint(equalTo: view.topAnchor, constant: 10),
            stack.bottomAnchor.constraint(equalTo: view.bottomAnchor, constant: -10),
            toggleButton.widthAnchor.constraint(greaterThanOrEqualToConstant: 92),
            toggleButton.heightAnchor.constraint(equalToConstant: 40),
        ])
    }

    private func configureVoiceCore() {
        guard let appGroup = Bundle.main.object(forInfoDictionaryKey: "KotoVoxAppGroup") as? String else {
            setStatus("App Group is missing from Info.plist.")
            return
        }
        do {
            try VoiceCoreClient.shared.configure(appGroup: appGroup)
        } catch {
            setStatus(error.localizedDescription)
        }
    }

    @objc private func toggleDictation() {
        if isTranscribing { return }
        if isRecording {
            stopRecordingAndTranscribe()
        } else {
            requestPermissionAndStart()
        }
    }

    private func requestPermissionAndStart() {
        let session = AVAudioSession.sharedInstance()
        switch session.recordPermission {
        case .granted:
            startRecording()
        case .denied:
            setStatus("Allow microphone access for KotoVox in Settings.")
        case .undetermined:
            session.requestRecordPermission { [weak self] granted in
                DispatchQueue.main.async {
                    if granted {
                        self?.startRecording()
                    } else {
                        self?.setStatus("Microphone permission was denied.")
                    }
                }
            }
        @unknown default:
            setStatus("Microphone permission is unavailable.")
        }
    }

    private func startRecording() {
        do {
            let session = AVAudioSession.sharedInstance()
            try session.setCategory(.record, mode: .measurement, options: [.allowBluetooth])
            try session.setActive(true)

            let input = audioEngine.inputNode
            let inputFormat = input.outputFormat(forBus: 0)
            guard inputFormat.sampleRate > 0,
                  let converter = AVAudioConverter(from: inputFormat, to: targetFormat) else {
                setStatus("Audio input format is unavailable.")
                return
            }
            self.converter = converter
            sampleLock.lock()
            samples.removeAll(keepingCapacity: true)
            sampleLock.unlock()

            input.removeTap(onBus: 0)
            input.installTap(onBus: 0, bufferSize: 1024, format: inputFormat) { [weak self] buffer, _ in
                self?.appendConverted(buffer: buffer, inputFormat: inputFormat)
            }
            audioEngine.prepare()
            try audioEngine.start()

            isRecording = true
            toggleButton.setTitle("Stop", for: .normal)
            toggleButton.backgroundColor = UIColor(red: 0.94, green: 0.27, blue: 0.27, alpha: 1.0)
            setStatus("Listening…")
        } catch {
            stopAudioEngine()
            setStatus("Could not start microphone: \(error.localizedDescription)")
        }
    }

    private func appendConverted(buffer: AVAudioPCMBuffer, inputFormat: AVAudioFormat) {
        guard let converter else { return }
        let ratio = targetSampleRate / inputFormat.sampleRate
        let capacity = AVAudioFrameCount(Double(buffer.frameLength) * ratio) + 64
        guard let output = AVAudioPCMBuffer(pcmFormat: targetFormat, frameCapacity: capacity) else {
            return
        }

        var consumed = false
        var conversionError: NSError?
        converter.convert(to: output, error: &conversionError) { _, statusPointer in
            if consumed {
                statusPointer.pointee = .noDataNow
                return nil
            }
            consumed = true
            statusPointer.pointee = .haveData
            return buffer
        }
        guard conversionError == nil,
              output.frameLength > 0,
              let channel = output.floatChannelData?[0] else {
            return
        }
        let chunk = Array(UnsafeBufferPointer(start: channel, count: Int(output.frameLength)))
        sampleLock.lock()
        samples.append(contentsOf: chunk)
        sampleLock.unlock()
    }

    private func stopRecordingAndTranscribe() {
        guard isRecording else { return }
        isRecording = false
        stopAudioEngine()

        sampleLock.lock()
        let captured = samples
        samples.removeAll(keepingCapacity: false)
        sampleLock.unlock()

        guard !captured.isEmpty else {
            resetIdle("No audio captured.")
            return
        }

        isTranscribing = true
        toggleButton.isEnabled = false
        toggleButton.setTitle("Transcribing…", for: .normal)
        setStatus("Transcribing…")

        DispatchQueue.global(qos: .userInitiated).async { [weak self] in
            let result = Result { try VoiceCoreClient.shared.transcribe(samples: captured) }
            DispatchQueue.main.async {
                self?.finishTranscription(result)
            }
        }
    }

    private func finishTranscription(_ result: Result<String, Error>) {
        isTranscribing = false
        toggleButton.isEnabled = true
        switch result {
        case .success(let text):
            let trimmed = text.trimmingCharacters(in: .whitespacesAndNewlines)
            if trimmed.isEmpty {
                resetIdle("No speech recognized. Try again.")
            } else {
                textDocumentProxy.insertText(trimmed)
                resetIdle("Inserted offline transcription.")
            }
        case .failure(let error):
            resetIdle(error.localizedDescription)
        }
    }

    private func stopAudioEngine() {
        if audioEngine.isRunning {
            audioEngine.stop()
        }
        audioEngine.inputNode.removeTap(onBus: 0)
        converter = nil
        try? AVAudioSession.sharedInstance().setActive(false, options: .notifyOthersOnDeactivation)
    }

    private func resetIdle(_ message: String) {
        toggleButton.setTitle("Dictate", for: .normal)
        toggleButton.backgroundColor = UIColor(red: 0.15, green: 0.39, blue: 0.92, alpha: 1.0)
        setStatus(message)
    }

    private func setStatus(_ message: String) {
        statusLabel.text = message
    }

    override func viewWillDisappear(_ animated: Bool) {
        super.viewWillDisappear(animated)
        if isRecording {
            isRecording = false
            stopAudioEngine()
        }
        sampleLock.lock()
        samples.removeAll()
        sampleLock.unlock()
    }
}
