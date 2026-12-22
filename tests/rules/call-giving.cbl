       IDENTIFICATION DIVISION.
       PROGRAM-ID. PROBE.
       DATA DIVISION.
       WORKING-STORAGE SECTION.
       01 PID BINARY-LONG.
       PROCEDURE DIVISION.
       MAIN-PARA.
           CALL "getpid" GIVING PID
           IF PID > 0
               DISPLAY "ran"
           END-IF
           STOP RUN.
