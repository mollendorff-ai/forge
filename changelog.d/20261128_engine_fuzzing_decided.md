### Changed

- **Fuzzing decided: none for now.** Forge's input is written by agents and skilled people, the engine is stateless, and a crash is let crash, with nothing in the engine catching it. Scorecard's Fuzzing check stays at 0 (E-SC-FUZZING).
- **Two items filed from that decision.** A panic should end one request and not `forge mcp` or the REST server (F-SERVERS-SURVIVE-PANIC, features lane), and an error that quotes a very long formula should cut it short (E-ERROR-LONG-FORMULA).
