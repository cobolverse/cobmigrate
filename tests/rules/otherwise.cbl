       IDENTIFICATION DIVISION.
       PROGRAM-ID. PROBE.
       DATA DIVISION.
       WORKING-STORAGE SECTION.
       01 A PIC 9 VALUE 2.
       PROCEDURE DIVISION.
       MAIN-PARA.
           IF A = 1
               DISPLAY "one"
           OTHERWISE
               DISPLAY "other".
           STOP RUN.
