       IDENTIFICATION DIVISION.
       PROGRAM-ID. PROBE.
       DATA DIVISION.
       WORKING-STORAGE SECTION.
       01 WORD-1 PIC X(6) VALUE "ABCABC".
       PROCEDURE DIVISION.
       MAIN-PARA.
           MOVE ZERO TO TALLY
           INSPECT WORD-1 TALLYING TALLY FOR ALL "A"
           DISPLAY TALLY
           IF TALLY > 1
               DISPLAY "more than one"
           END-IF
           STOP RUN.
